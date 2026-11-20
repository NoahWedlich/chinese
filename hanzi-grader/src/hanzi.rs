
use std::ops;

#[derive(Debug, Clone, Copy)]
pub struct Point {
    x: f32,
    y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Point { x, y }
    }
    
    pub fn dot(&self, other: &Point) -> f32 {
        self.x * other.x + self.y * other.y
    }
    
    pub fn magnitude_sq(&self) -> f32 {
        self.dot(self)
    }
    
    pub fn magnitude(&self) -> f32 {
        self.magnitude_sq().sqrt()
    }
    
    pub fn normalize(&self) -> Point {
        let mag = self.magnitude();
        if mag == 0.0 {
            Point::new(0.0, 0.0)
        } else {
            *self * (1.0 / mag)
        }
    }

    pub fn distance_sq(&self, other: &Point) -> f32 {
        (*self - *other).magnitude_sq()
    }
    
    pub fn distance(&self, other: &Point) -> f32 {
        (*self - *other).magnitude()
    }
    
    pub fn angle(&self, prev: &Point, next: &Point) -> f32 {
        let prev_to_self = *self - *prev;
        let next_to_self = *self - *next;
        
        let dot = prev_to_self.dot(&next_to_self);
        let magnitudes = prev_to_self.magnitude() * next_to_self.magnitude();
        
        if magnitudes == 0.0 {
            0.0
        } else {
            dot / magnitudes
        }
    }
    
    pub fn translate(&self, dx: f32, dy: f32) -> Point {
        Point::new(self.x + dx, self.y + dy)
    }
    
    pub fn scale(&self, factor: f32, center: &Point) -> Point {    
        *center + (*self - *center) * factor
    }
    
    pub fn lerp(&self, other: &Point, t: f32) -> Point {
        *self + (*other - *self) * t
    }
}

impl ops::Add<Point> for Point {
    type Output = Point;

    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }
}

impl ops::Sub<Point> for Point {
    type Output = Point;

    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }
}

impl ops::Mul<f32> for Point {
    type Output = Point;

    fn mul(self, scalar: f32) -> Point {
        Point::new(self.x * scalar, self.y * scalar)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

impl Rect {
    pub fn new(points: impl Iterator<Item = Point>) -> Self {
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for point in points {
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }

        Rect { min_x, min_y, max_x, max_y }
    }

    pub fn width(&self) -> f32 {
        self.max_x - self.min_x
    }
    
    pub fn height(&self) -> f32 {
        self.max_y - self.min_y
    }
    
    pub fn max_dim(&self) -> f32 {
        self.width().max(self.height())
    }
    
    pub fn center(&self) -> Point {
        Point::new(
            (self.min_x + self.max_x) / 2.0,
            (self.min_y + self.max_y) / 2.0
        )
    }
}

#[derive(Debug, Clone)]
pub struct Stroke {
    points: Vec<Point>,
    tangents: Vec<Point>,
    centroid: Point,
    length: f32,
    chord: Point,
}

#[derive(Debug, Clone)]
pub struct DTWMetrics {
    total_cost: f32,
    avg_angle_error: f32,
    centroid_error: f32,
    max_local_error: f32,
}

impl Stroke {
    pub fn new(points: &[Point], min_dist: f32, max_dist: f32) -> Self {
        let mut sampled = Vec::with_capacity(points.len());
        sampled.push(points[0]);
        
        let mut previous = points[0];
        for i in 1..points.len()-1 {
            let current = points[i];
            let next = points[i + 1];
            
            let dist = previous.distance(&current);
            let angle = previous.angle(&current, &next);
            
            if dist >= min_dist || (angle >= -0.5 && dist >= min_dist * 0.25) {
                let steps = (dist / max_dist).ceil() as usize;
                for step in 1..=steps {
                    let t = step as f32 / steps as f32;
                    sampled.push(previous.lerp(&current, t));
                }
                
                previous = current;
            }
        }
        
        let sampled_length = sampled.len();
        let last = points[points.len() - 1];
        let dist = previous.distance(&last);
        
        if dist < min_dist && sampled_length > 1 {
            sampled[sampled_length - 1] = last;
        } else {
            let steps = (dist / max_dist).ceil() as usize;
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                sampled.push(previous.lerp(&last, t));
            }
        }
        
        if sampled.len() < 2 {
            panic!("Stroke must have at least 2 points");
        }
        
        let mut tangents = Vec::with_capacity(sampled.len());
        let mut centroid = Point::new(0.0, 0.0);
        let mut arc_length = 0.0;
        
        for i in 0..sampled.len() {
            let point = sampled[i];
            
            centroid = centroid + point;
            
            let tangent ;
            if i == 0 {
                tangent = sampled[i + 1] - point;
            } else {
                if i == sampled.len() - 1 {
                    tangent = point - sampled[i - 1];
                    arc_length += sampled[i - 1].distance(&point);
                } else {
                    tangent = sampled[i + 1] - sampled[i - 1];
                    arc_length += sampled[i - 1].distance(&point);
                }
            };
            tangents.push(tangent.normalize());
        }
        
        centroid = centroid * (1.0 / sampled.len() as f32);
        
        let chord = sampled[sampled.len() - 1] - sampled[0];
        
        Self {
            points: sampled,
            tangents,
            centroid,
            length: arc_length,
            chord
        }
    }
    
    pub fn dtw(&self, other: &Stroke, angle_weight: f32) -> DTWMetrics {
        let m = self.points.len();
        let n = other.points.len();
        
        #[derive(Debug, Clone, Copy, Default)]
        struct DWTCell {
            cum_cost: f32,
            cum_angle_error: f32,
            max_local_error: f32,
            steps: usize,
        }
        
        let mut dp_buffer = vec![vec![DWTCell::default(); n]; m];
        
        for i in 0..m {
            for j in 0..n {
                let point_a = self.points[i] - self.centroid;
                let point_b = other.points[j] - other.centroid;
                let dist = point_a.distance(&point_b);
                
                let tangent_a = self.tangents[i];
                let tangent_b = other.tangents[j];
                let angle_error = 1.0 - tangent_a.dot(&tangent_b).clamp(-1.0, 1.0);
                
                let step_cost = dist + angle_weight * angle_error;
                
                let mut previous_cell = None;
                if j > 0 {
                    previous_cell = Some(dp_buffer[i][j-1]);
                }
                
                if i > 0 {
                    if let Some(ref mut cell) = previous_cell {
                        if dp_buffer[i-1][j].cum_cost < cell.cum_cost {
                            *cell = dp_buffer[i-1][j];
                        }
                    } else {
                        previous_cell = Some(dp_buffer[i-1][j]);
                    }
                }
                
                if i > 0 && j > 0 {
                    if let Some(ref mut cell) = previous_cell {
                        if dp_buffer[i-1][j-1].cum_cost < cell.cum_cost {
                            *cell = dp_buffer[i-1][j-1];
                        }
                    } else {
                        previous_cell = Some(dp_buffer[i-1][j-1]);
                    }
                }
                
                dp_buffer[i][j] = if let Some(ref mut cell) = previous_cell {
                    DWTCell {
                        cum_cost: step_cost + cell.cum_cost,
                        cum_angle_error: angle_error + cell.cum_angle_error,
                        max_local_error: dist.max(cell.max_local_error),
                        steps: 1 + cell.steps,
                    }
                } else {
                    DWTCell {
                        cum_cost: step_cost,
                        cum_angle_error: angle_error,
                        max_local_error: dist,
                        steps: 1,
                    }
                };
            }
        }
        
        let last_cell = dp_buffer[m - 1][n - 1];
        let centroid_error = (self.centroid - other.centroid).magnitude();
        let total_cost = centroid_error + last_cell.cum_cost / last_cell.steps as f32;
        let avg_angle_error = last_cell.cum_angle_error / last_cell.steps as f32;
        let max_local_error = last_cell.max_local_error;
        

        DTWMetrics {
            total_cost,
            avg_angle_error,
            max_local_error,
            centroid_error
        }
    }
    
    pub fn is_accent(&self) -> bool {
        self.length < 0.05
    }

    pub fn is_line(&self) -> bool {
        !self.is_accent() && self.chord.magnitude() >= self.length * 0.95
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum Constraint {
    Equal,
    Shorter,
    Longer
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProportionConstraint {
    stroke_a: usize,
    stroke_b: usize,
    constraint: Constraint,
}

impl ProportionConstraint {
    pub fn offset_strokes(&self, offset: usize) -> ProportionConstraint {
        ProportionConstraint {
            stroke_a: self.stroke_a + offset,
            stroke_b: self.stroke_b + offset,
            constraint: self.constraint
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StrokeError {
    WrongDirection { angle_error: f32 },
    ShiftedTooFar { shift_dist: f32 },
    IncorrectShape { local_error: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum CharacterError {
    WrongOrder { expected: usize, actual: usize },
    WrongProportion { source: ProportionConstraint, target: Constraint },
    StrokeError { stroke: usize, error: StrokeError }
}

impl CharacterError {
    pub fn offset_strokes(&self, offset: usize) -> CharacterError {
        match self {
            CharacterError::WrongOrder { expected, actual } =>
                CharacterError::WrongOrder { expected: expected + offset, actual: actual + offset },
            CharacterError::WrongProportion { source, target } =>
                CharacterError::WrongProportion { source: source.offset_strokes(offset), target: *target },
            CharacterError::StrokeError { stroke, error } =>
                CharacterError::StrokeError { stroke: stroke + offset, error: *error }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImmediateError {
    IncorrectStrokeCount { expected: usize, actual: usize },
    FailedToMatchStroke { stroke: usize }
}

impl ImmediateError {
    pub fn offset_strokes(&self, offset: usize) -> ImmediateError {
        match self {
            ImmediateError::IncorrectStrokeCount { expected, actual } =>
                ImmediateError::IncorrectStrokeCount { expected: expected + offset, actual: actual + offset },
            ImmediateError::FailedToMatchStroke { stroke } =>
                ImmediateError::FailedToMatchStroke { stroke: stroke + offset }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GradingResult {
    Matched,
    ImmediateFail(ImmediateError),
    FailedMatch(Vec<CharacterError>)
}

pub struct Character {
    strokes: Vec<Stroke>,
    constraints: Vec<ProportionConstraint>,
}

impl Character {
    pub fn new(stroke_points: Vec<Vec<Point>>, min_scale: f32, min_dist: f32, max_dist: f32) -> Self {
        let bb = Rect::new(stroke_points.iter().flatten().copied());
        
        let center = bb.center();
        let scale = bb.max_dim().max(min_scale);
        
        let normed_center = Point::new(0.5, 0.5);
        
        let mut strokes: Vec<Stroke> = Vec::with_capacity(stroke_points.len());
        for stroke_points in stroke_points {
            let normed_points: Vec<Point> = stroke_points.into_iter().map(|p| {
                normed_center + (p - center) * (1.0 / scale)
            }).collect();
            
            strokes.push(Stroke::new(&normed_points, min_dist, max_dist));
        }
        
        let mut constraints: Vec<ProportionConstraint> = Vec::new();
        for i in 0..strokes.len() {
            for j in (i + 1)..strokes.len() {
                let line_a = &strokes[i];
                let line_b = &strokes[j];
                
                if line_a.is_line() && line_b.is_line() {
                    let chord_a = line_a.chord.normalize();
                    let chord_b = line_b.chord.normalize();
                    
                    if chord_a.dot(&chord_b).abs() >= 0.978 {
                        let factor = line_a.length / line_b.length;
                        let constraint = if factor < 0.95 {
                            Constraint::Shorter
                        } else if factor > 1.05 {
                            Constraint::Longer
                        } else {
                            Constraint::Equal
                        };
                        
                        constraints.push(ProportionConstraint {
                            stroke_a: i,
                            stroke_b: j,
                            constraint
                        });
                    }
                }
            }
        }

        Character { strokes, constraints }
    }
    
    pub fn grade(&self, target: &Character, angle_weight: f32) -> GradingResult {
        if self.strokes.len() != target.strokes.len() {
            return GradingResult::ImmediateFail(ImmediateError::IncorrectStrokeCount {
                expected: target.strokes.len(),
                actual: self.strokes.len()
            });
        }

        let mut possible_matches = Vec::with_capacity(self.strokes.len());
        for (i, stroke) in self.strokes.iter().enumerate() {
            for (j, target_stroke) in target.strokes.iter().enumerate() {
                let center_dist = stroke.centroid.distance(&target_stroke.centroid);
                if center_dist < 0.5 {
                    let metrics = stroke.dtw(target_stroke, angle_weight);
                    possible_matches.push((i, j, metrics));
                }
            }
        }
        
        possible_matches.sort_by(|a, b| {
            a.2.total_cost.partial_cmp(&b.2.total_cost).unwrap()
        });
        
        let mut source_matched = vec![false; self.strokes.len()];
        let mut target_matched = vec![false; target.strokes.len()];
        
        let mut matches = Vec::with_capacity(self.strokes.len());
        
        for (i, j, metrics) in possible_matches {
            if !source_matched[i] && !target_matched[j] {
                source_matched[i] = true;
                target_matched[j] = true;
                matches.push((i, j, metrics));
            }
        }
        
        for (i, matched) in source_matched.iter().enumerate() {
            if !matched {
                return GradingResult::ImmediateFail(ImmediateError::FailedToMatchStroke {
                    stroke: i
                });
            }
        }
        
        let mut errors = Vec::new();
        for (i, j, metrics) in &matches {
            if i != j {
                errors.push(CharacterError::WrongOrder { expected: *j, actual: *i });
            }
            
            if metrics.avg_angle_error > 0.65 {
                errors.push(CharacterError::StrokeError {
                    stroke: *i,
                    error: StrokeError::WrongDirection { angle_error: metrics.avg_angle_error }
                });
            }
            
            if metrics.centroid_error > 0.15 {
                errors.push(CharacterError::StrokeError {
                    stroke: *i,
                    error: StrokeError::ShiftedTooFar { shift_dist: metrics.centroid_error }
                });
            }
            
            if metrics.max_local_error > 0.25 {
                errors.push(CharacterError::StrokeError {
                    stroke: *i,
                    error: StrokeError::IncorrectShape { local_error: metrics.max_local_error }
                });
            }
        }
        
        for target_constraint in &target.constraints {
            let target_a = target_constraint.stroke_a;
            let target_b = target_constraint.stroke_b;
            
            let mut source_a = 0;
            let mut source_b = 0;
            for (source, target, _) in &matches {
                if *target == target_a {
                    source_a = *source;
                }
                
                if *target == target_b {
                    source_b = *source;
                }
            }
            
            let source_stroke_a = &self.strokes[source_a];
            let source_stroke_b = &self.strokes[source_b];
            let factor = source_stroke_a.length / source_stroke_b.length;
            
            let source_constraint = if factor < 0.9 {
                Constraint::Shorter
            } else if factor > 1.1 {
                Constraint::Longer
            } else {
                Constraint::Equal
            };
            
            if source_constraint != target_constraint.constraint {
                errors.push(CharacterError::WrongProportion {
                    source: ProportionConstraint {
                        stroke_a: source_a,
                        stroke_b: source_b,
                        constraint: source_constraint
                    },
                    target: target_constraint.constraint
                })
            }
        }
        
        if errors.is_empty() {
            GradingResult::Matched
        } else {
            GradingResult::FailedMatch(errors)
        }
    }
}

pub struct Word {
    raw_strokes: Vec<Vec<Point>>
}

impl Word {
    pub fn new(raw_strokes: Vec<Vec<Point>>) -> Self {
        Word { raw_strokes }
    }
    
    pub fn grade(&self, targets: &[Character], min_dist: f32, max_dist: f32, angle_weight: f32) -> GradingResult {
        let total_strokes = targets.iter().map(|c| c.strokes.len()).sum();
        
        if self.raw_strokes.len() != total_strokes {
            return GradingResult::ImmediateFail(ImmediateError::IncorrectStrokeCount {
                expected: total_strokes, actual: self.raw_strokes.len()
            });
        }
        
        let mut pairs = Vec::new();
        let mut stroke_offset = 0;
        for target in targets {
            let stroke_count = target.strokes.len();
            let stroke_range = stroke_offset..stroke_offset + stroke_count;
            
            let strokes = &self.raw_strokes[stroke_range];
            let split_character = Character::new(
                strokes.to_vec(),
                0.15,
                min_dist,
                max_dist
            );
            pairs.push((stroke_offset, split_character, target));
            
            stroke_offset += stroke_count;
        }
        
        let mut errors = Vec::new();
        for (stroke_offset, split_character, target) in pairs {
            match split_character.grade(target, angle_weight) {
                GradingResult::Matched => (),
                GradingResult::FailedMatch(errs) => {
                    for err in errs {
                        errors.push(err.offset_strokes(stroke_offset));
                    }
                },
                GradingResult::ImmediateFail(err) => {
                    return GradingResult::ImmediateFail(err.offset_strokes(stroke_offset));
                }
            }
        }
        
        if errors.is_empty() {
            GradingResult::Matched
        } else {
            GradingResult::FailedMatch(errors)
        }
    }
}





#[cfg(test)]
mod tests {
    use super::*;

    const MIN_SCALE: f32 = 0.15;
    const MIN_DIST: f32 = 0.03;
    const MAX_DIST: f32 = 0.06;
    const ANGLE_WEIGHT: f32 = 0.25;

    fn pts(coords: &[(f32, f32)]) -> Vec<Point> {
        coords.iter().map(|&(x, y)| Point::new(x, y)).collect()
    }

    /// Helper for 土 (earth): short top horizontal, vertical, long bottom horizontal
    fn char_tu() -> Character {
        Character::new(
            vec![
                pts(&[(0.3, 0.35), (0.7, 0.35)]), // 0: short horizontal (len 0.4)
                pts(&[(0.5, 0.10), (0.5, 0.85)]), // 1: vertical
                pts(&[(0.1, 0.85), (0.9, 0.85)]), // 2: long horizontal (len 0.8)
            ],
            MIN_SCALE,
            MIN_DIST,
            MAX_DIST,
        )
    }

    /// Helper for 士 (scholar): long top horizontal, vertical, short bottom horizontal
    fn char_shi() -> Character {
        Character::new(
            vec![
                pts(&[(0.1, 0.35), (0.9, 0.35)]), // 0: long horizontal (len 0.8)
                pts(&[(0.5, 0.10), (0.5, 0.85)]), // 1: vertical
                pts(&[(0.3, 0.85), (0.7, 0.85)]), // 2: short horizontal (len 0.4)
            ],
            MIN_SCALE,
            MIN_DIST,
            MAX_DIST,
        )
    }

    #[test]
    fn test_spatial_resampling_subdivides_and_keeps_corners() {
        // Sharp 90-degree corner (横折) with a tiny jitter point near the start
        let raw = pts(&[
            (0.0, 0.0),
            (0.005, 0.0), // micro-jitter (< min_dist, straight) -> skipped
            (0.5, 0.0),   // sharp corner -> kept & subdivided
            (0.5, 0.5),   // end -> kept & subdivided
        ]);

        let stroke = Stroke::new(&raw, MIN_DIST, MAX_DIST);

        // Total length is 1.0; with max_dist = 0.06, should have ~18 points
        assert!(stroke.points.len() >= 16);
        assert!((stroke.length - 1.0).abs() < 1e-4);

        // Verify the sharp corner (0.5, 0.0) was preserved exactly
        assert!(stroke.points.iter().any(|p| p.distance(&Point::new(0.5, 0.0)) < 1e-5));
    }

    #[test]
    fn test_scale_and_translation_invariance() {
        let target = char_tu();

        // User draws 土 much larger and shifted to (100, 200)
        let user = Character::new(
            vec![
                pts(&[(130.0, 235.0), (170.0, 235.0)]),
                pts(&[(150.0, 210.0), (150.0, 285.0)]),
                pts(&[(110.0, 285.0), (190.0, 285.0)]),
            ],
            MIN_SCALE,
            MIN_DIST,
            MAX_DIST,
        );

        assert!(matches!(user.grade(&target, ANGLE_WEIGHT), GradingResult::Matched));
    }

    #[test]
    fn test_wrong_stroke_order() {
        let target = char_tu();

        // User draws vertical (1) before top horizontal (0)
        let user = Character::new(
            vec![
                pts(&[(0.5, 0.10), (0.5, 0.85)]),
                pts(&[(0.3, 0.35), (0.7, 0.35)]),
                pts(&[(0.1, 0.85), (0.9, 0.85)]),
            ],
            MIN_SCALE,
            MIN_DIST,
            MAX_DIST,
        );

        match user.grade(&target, ANGLE_WEIGHT) {
            GradingResult::FailedMatch(errors) => {
                assert!(errors.iter().any(|e| matches!(
                    e,
                    CharacterError::WrongOrder { expected: 1, actual: 0 }
                )));
                assert!(errors.iter().any(|e| matches!(
                    e,
                    CharacterError::WrongOrder { expected: 0, actual: 1 }
                )));
            }
            _ => panic!("Expected FailedMatch with WrongOrder"),
        }
    }

    #[test]
    fn test_wrong_direction() {
        let target = char_tu();

        // User draws the bottom horizontal right-to-left instead of left-to-right
        let user = Character::new(
            vec![
                pts(&[(0.3, 0.35), (0.7, 0.35)]),
                pts(&[(0.5, 0.10), (0.5, 0.85)]),
                pts(&[(0.9, 0.85), (0.1, 0.85)]), // reversed!
            ],
            MIN_SCALE,
            MIN_DIST,
            MAX_DIST,
        );

        match user.grade(&target, ANGLE_WEIGHT) {
            GradingResult::FailedMatch(errors) => {
                assert!(errors.iter().any(|e| matches!(
                    e,
                    CharacterError::StrokeError {
                        stroke: 2,
                        error: StrokeError::WrongDirection { .. }
                    }
                )));
            }
            _ => panic!("Expected FailedMatch with WrongDirection"),
        }
    }

    #[test]
    fn test_tu_vs_shi_proportion_error() {
        let target = char_tu();
        let user_wrote_shi = char_shi();

        match user_wrote_shi.grade(&target, ANGLE_WEIGHT) {
            GradingResult::FailedMatch(errors) => {
                assert!(errors.iter().any(|e| matches!(
                    e,
                    CharacterError::WrongProportion {
                        target: Constraint::Shorter,
                        ..
                    }
                )));
            }
            _ => panic!("Writing 士 instead of 土 should fail proportion check"),
        }
    }

    #[test]
    fn test_multi_character_word_and_offset_errors() {
        let targets = vec![char_tu(), char_shi()];

        // First char (土, 3 strokes) is correct; second char (士, 3 strokes) has reversed bottom stroke (global index 5)
        let word = Word::new(vec![
            // Char 0: 土
            pts(&[(0.3, 0.35), (0.7, 0.35)]),
            pts(&[(0.5, 0.10), (0.5, 0.85)]),
            pts(&[(0.1, 0.85), (0.9, 0.85)]),
            // Char 1: 士 (placed further right on canvas, last stroke reversed)
            pts(&[(2.1, 0.35), (2.9, 0.35)]),
            pts(&[(2.5, 0.10), (2.5, 0.85)]),
            pts(&[(2.7, 0.85), (2.3, 0.85)]), // global stroke index 5
        ]);

        match word.grade(&targets, MIN_DIST, MAX_DIST, ANGLE_WEIGHT) {
            GradingResult::FailedMatch(errors) => {
                assert!(errors.iter().any(|e| matches!(
                    e,
                    CharacterError::StrokeError {
                        stroke: 5,
                        error: StrokeError::WrongDirection { .. }
                    }
                )));
            }
            _ => panic!("Expected FailedMatch on stroke 5 of second character"),
        }
    }
}
