use serde::{Deserialize, Serialize};

use std::ops;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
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
    centroid: Point
}

#[derive(Debug, Clone)]
pub struct DTWMetrics {
    pub total_cost: f32,
    pub avg_angle_error: f32,
    pub centroid_error: f32,
    pub max_local_error: f32,
    pub is_reversed: bool,
}

impl Stroke {
    pub fn new(points: &[Point], min_dist: f32, max_dist: f32) -> Self {
        if points.is_empty() {
            return Self {
                points: vec![Point::new(0.0, 0.0), Point::new(1e-5, 0.0)],
                tangents: vec![Point::new(1.0, 0.0), Point::new(1.0, 0.0)],
                centroid: Point::new(0.0, 0.0)
            };
        }
        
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
            sampled.push(sampled[0] + Point::new(1e-5, 0.0));
        }
        
        let mut tangents = Vec::with_capacity(sampled.len());
        let mut centroid = Point::new(0.0, 0.0);
        
        for i in 0..sampled.len() {
            let point = sampled[i];
            
            centroid = centroid + point;
            
            let tangent = if i == 0 {
                sampled[i + 1] - point
            } else if i == sampled.len() - 1 {
                point - sampled[i - 1]
            } else {
                sampled[i + 1] - sampled[i - 1]
            };
            tangents.push(tangent.normalize());
        }
        
        centroid = centroid * (1.0 / sampled.len() as f32);
        
        Self {
            points: sampled,
            tangents,
            centroid
        }
    }
    
    pub fn directional_dtw(&self, other: &Stroke, angle_weight: f32, reverse: bool) -> DTWMetrics {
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
            let point_a = self.points[i] - self.centroid;
            let tangent_a = self.tangents[i];
            
            for j in 0..n {
                let other_idx = if reverse { n - 1 - j } else { j };
                
                let point_b = other.points[other_idx] - other.centroid;
                let tangent_b = if reverse {
                    other.tangents[other_idx] * -1.0
                } else {
                    other.tangents[other_idx]
                };

                let dist = point_a.distance(&point_b);
                let angle_error = 1.0 - tangent_a.dot(&tangent_b).clamp(-1.0, 1.0);
                let step_cost = dist + angle_weight * angle_error;
                
                let mut previous_cell = None;
                if j > 0 {
                    previous_cell = Some(dp_buffer[i][j-1]);
                }
                
                if i > 0 {
                    let top = dp_buffer[i - 1][j];
                    previous_cell = Some(match previous_cell {
                        Some(c) if top.cum_cost < c.cum_cost => top,
                        Some(c) => c,
                        None => top,
                    });
                }
                
                if i > 0 && j > 0 {
                    let diag = dp_buffer[i - 1][j - 1];
                    previous_cell = Some(match previous_cell {
                        Some(c) if diag.cum_cost < c.cum_cost => diag,
                        Some(c) => c,
                        None => diag,
                    });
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
            centroid_error,
            is_reversed: reverse
        }
    }
    
    pub fn bidirectional_dtw(&self, other: &Stroke, angle_weight: f32) -> DTWMetrics {
        let forward = self.directional_dtw(other, angle_weight, false);
        let backward = self.directional_dtw(other, angle_weight, true);

        if backward.total_cost + 0.08 < forward.total_cost {
            backward
        } else {
            forward
        }
    }
}

fn solve_hungarian(cost_matrix: &[Vec<f32>]) -> Vec<usize> {
    let n = cost_matrix.len();
    
    if n == 0 {
        return Vec::new();
    }
    
    let mut u = vec![0.0_f32; n + 1];
    let mut v = vec![0.0_f32; n + 1];
    let mut p = vec![0_usize; n + 1];
    
    let mut way = vec![0_usize; n + 1];
    
    for i in 1..=n {
        p[0] = i;
        
        let mut j0 = 0_usize;
        let mut minv = vec![f32::INFINITY; n + 1];
        let mut used = vec![false; n + 1];
        
        loop {
            used[j0] = true;
            
            let i0 = p[j0];
            
            let mut delta = f32::INFINITY;
            let mut j1 = 0_usize;
            
            for j in 1..=n {
                if !used[j] {
                    let cur = cost_matrix[i0 - 1][j - 1] - u[i0] - v[j];
                    
                    if cur < minv[j] {
                        minv[j] = cur;
                        way[j] = j0;
                    }
                    
                    if minv[j] < delta {
                        delta = minv[j];
                        j1 = j;
                    }
                }
            }
            
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        
        loop {
            let j1 = way[j0];
            
            p[j0] = p[j1];
            j0 = j1;
            
            if j0 == 0 {
                break;
            }
        }
    }
    
    let mut assignment = vec![0_usize; n];
    for j in 1..=n {
        if p[j] > 0 {
            assignment[p[j] - 1] = j - 1;
        }
    }
    
    assignment
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum StrokeError {
    WrongDirection { angle_error: f32 },
    ShiftedTooFar { shift_dist: f32 },
    IncorrectShape { local_error: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CharacterError {
    WrongOrder {
        expected: usize,
        actual: usize,
    },
    StrokeError {
        stroke: usize,
        error: StrokeError,
    },
}

impl CharacterError {
    pub fn offset_strokes(&self, offset: usize) -> CharacterError {
        match self {
            CharacterError::WrongOrder { expected, actual } => CharacterError::WrongOrder {
                expected: expected + offset,
                actual: actual + offset,
            },
            CharacterError::StrokeError { stroke, error } => CharacterError::StrokeError {
                stroke: stroke + offset,
                error: *error,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ImmediateError {
    IncorrectStrokeCount { expected: usize, actual: usize },
    FailedToMatchStroke { stroke: usize }
}

impl ImmediateError {
    pub fn offset_strokes(&self, offset: usize) -> ImmediateError {
        match self {
            ImmediateError::IncorrectStrokeCount { expected, actual } => {
                ImmediateError::IncorrectStrokeCount {
                    expected: expected + offset,
                    actual: actual + offset,
                }
            }
            ImmediateError::FailedToMatchStroke { stroke } => ImmediateError::FailedToMatchStroke {
                stroke: stroke + offset,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GradingResult {
    Matched,
    ImmediateFail(ImmediateError),
    FailedMatch(Vec<CharacterError>)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GradingConfig {
    pub min_scale: f32,
    pub min_dist: f32,
    pub max_dist: f32,
    pub angle_weight: f32,
    pub max_centroid_match_dist: f32,
    pub max_avg_angle_error: f32,
    pub max_centroid_error: f32,
    pub max_local_error: f32,
    pub neighbor_weight: f32,
}

impl Default for GradingConfig {
    fn default() -> Self {
        Self {
            min_scale: 0.15,
            min_dist: 0.03,
            max_dist: 0.06,
            angle_weight: 0.25,
            max_centroid_match_dist: 0.50,
            max_avg_angle_error: 0.65,
            max_centroid_error: 0.18,
            max_local_error: 0.25,
            neighbor_weight: 0.65,
        }
    }
}

pub struct Character {
    strokes: Vec<Stroke>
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

        Character { strokes }
    }
    
    fn compute_local_relational_shift(
        &self,
        target: &Character,
        assignment: &[usize],
        u_idx: usize,
        t_idx: usize,
    ) -> f32 {
        let n = self.strokes.len();
        
        if n <= 1 {
            return (self.strokes[u_idx].centroid - target.strokes[t_idx].centroid).magnitude();
        }
        
        let mut neighbors: Vec<(usize, f32)> = (0..n)
            .filter(|&k| k != u_idx)
            .map(|k| {
                let dist = self.strokes[u_idx]
                    .centroid
                    .distance(&self.strokes[k].centroid);
                (k, dist)
            })
            .collect();
        
        neighbors.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        
        let k_count = neighbors.len().min(3);
        
        let mut weighted_err_sum = 0.0;
        let mut weight_sum = 0.0;
        
        for &(u_nbr, dist) in &neighbors[..k_count] {
            let t_nbr = assignment[u_nbr];
            
            let user_rel_vec = self.strokes[u_idx].centroid - self.strokes[u_nbr].centroid;
            let target_rel_vec = target.strokes[t_idx].centroid - target.strokes[t_nbr].centroid;
            
            let rel_err = (user_rel_vec - target_rel_vec).magnitude();
            
            let weight = 1.0 / (dist + 0.15);
            
            weighted_err_sum += rel_err * weight;
            weight_sum += weight;
        }
        
        weighted_err_sum / weight_sum
    }

    pub fn grade(&self, target: &Character, config: &GradingConfig) -> GradingResult {
        let n = self.strokes.len();
        
        if n != target.strokes.len() {
            return GradingResult::ImmediateFail(ImmediateError::IncorrectStrokeCount {
                expected: target.strokes.len(),
                actual: n,
            });
        }
        
        const UNMATCHABLE_COST: f32 = 1e5;
        
        let mut metrics_matrix = vec![vec![None; n]; n];
        let mut cost_matrix = vec![vec![UNMATCHABLE_COST; n]; n];
        
        for i in 0..n {
            for j in 0..n {
                let center_dist = self.strokes[i]
                    .centroid
                    .distance(&target.strokes[j].centroid);
                
                if center_dist < config.max_centroid_match_dist {
                    let metrics = self.strokes[i].bidirectional_dtw(
                        &target.strokes[j],
                        config.angle_weight
                    );
                    
                    cost_matrix[i][j] = metrics.total_cost;
                    metrics_matrix[i][j] = Some(metrics);
                }
            }
        }
        
        let mut assignment = solve_hungarian(&cost_matrix);
        
        for (i, &j) in assignment.iter().enumerate() {
            if cost_matrix[i][j] >= UNMATCHABLE_COST || metrics_matrix[i][j].is_none() {
                return GradingResult::ImmediateFail(ImmediateError::FailedToMatchStroke {
                    stroke: i,
                });
            }
        }
        
        if n >= 2 && config.neighbor_weight > 0.0 {
            for _pass in 0..2 {
                let mut improved = false;
                
                for i in 0..n {
                    for k in (i + 1)..n {
                        let j = assignment[i];
                        let l = assignment[k];
                        
                        if metrics_matrix[i][l].is_none() || metrics_matrix[k][j].is_none() {
                            continue;
                        }
                        
                        let curr_shape = cost_matrix[i][j] + cost_matrix[k][l];
                        let swap_shape = cost_matrix[i][l] + cost_matrix[k][j];
                        
                        let curr_rel =
                            self.compute_local_relational_shift(target, &assignment, i, j)
                                + self.compute_local_relational_shift(target, &assignment, k, l);
                        
                        let mut swapped_assignment = assignment.clone();
                        swapped_assignment[i] = l;
                        swapped_assignment[k] = j;
                        
                        let swap_rel =
                            self.compute_local_relational_shift(target, &swapped_assignment, i, l)
                                + self.compute_local_relational_shift(target, &swapped_assignment, k, j);
                        
                        let curr_total = curr_shape + config.neighbor_weight * curr_rel;
                        let swap_total = swap_shape + config.neighbor_weight * swap_rel;
                        
                        if swap_total + 1e-4 < curr_total {
                            assignment = swapped_assignment;
                            improved = true;
                        }
                    }
                }
                
                if !improved {
                    break;
                }
            }
        }
        
        let mut errors = Vec::new();
        for (i, &j) in assignment.iter().enumerate() {
            let metrics = metrics_matrix[i][j].as_ref().unwrap();
            
            if i != j {
                errors.push(CharacterError::WrongOrder {
                    expected: j,
                    actual: i,
                });
            }
            
            if metrics.is_reversed || metrics.avg_angle_error > config.max_avg_angle_error {
                let reported_angle_err = if metrics.is_reversed {
                    2.0 - metrics.avg_angle_error
                } else {
                    metrics.avg_angle_error
                };
                
                errors.push(CharacterError::StrokeError {
                    stroke: i,
                    error: StrokeError::WrongDirection {
                        angle_error: reported_angle_err,
                    },
                });
            }
            
            let local_shift = self.compute_local_relational_shift(target, &assignment, i, j);
            if local_shift > config.max_centroid_error {
                errors.push(CharacterError::StrokeError {
                    stroke: i,
                    error: StrokeError::ShiftedTooFar {
                        shift_dist: local_shift,
                    },
                });
            }
            
            if metrics.max_local_error > config.max_local_error {
                errors.push(CharacterError::StrokeError {
                    stroke: i,
                    error: StrokeError::IncorrectShape {
                        local_error: metrics.max_local_error,
                    },
                });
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
    
    pub fn grade(&self, targets: &[Character], config: &GradingConfig) -> GradingResult {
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
                config.min_scale,
                config.min_dist,
                config.max_dist
            );
            pairs.push((stroke_offset, split_character, target));
            
            stroke_offset += stroke_count;
        }
        
        let mut errors = Vec::new();
        for (stroke_offset, split_character, target) in pairs {
            match split_character.grade(target, config) {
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
    
    const CONFIG: GradingConfig = GradingConfig {
        min_scale: 0.15,
        min_dist: 0.03,
        max_dist: 0.06,
        angle_weight: 0.25,
        max_centroid_match_dist: 0.50,
        max_avg_angle_error: 0.65,
        max_centroid_error: 0.18,
        max_local_error: 0.25,
        neighbor_weight: 0.65,
    };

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
            CONFIG.min_scale,
            CONFIG.min_dist,
            CONFIG.max_dist,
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
            CONFIG.min_scale,
            CONFIG.min_dist,
            CONFIG.max_dist,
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

        let stroke = Stroke::new(&raw, CONFIG.min_dist, CONFIG.max_dist);

        // Total length is 1.0; with max_dist = 0.06, should have ~18 points
        assert!(stroke.points.len() >= 16);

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
            CONFIG.min_scale,
            CONFIG.min_dist,
            CONFIG.max_dist,
        );

        assert!(matches!(user.grade(&target, &CONFIG), GradingResult::Matched));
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
            CONFIG.min_scale,
            CONFIG.min_dist,
            CONFIG.max_dist,
        );

        match user.grade(&target, &CONFIG) {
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
            CONFIG.min_scale,
            CONFIG.min_dist,
            CONFIG.max_dist,
        );

        match user.grade(&target, &CONFIG) {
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

        match word.grade(&targets, &CONFIG) {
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
