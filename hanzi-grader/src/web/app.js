import init, { GraderEngine } from "../../pkg/hanzi_grader.js";

const SLIDER_SPECS = [
    { key: "angle_weight", label: "Angle Weight", min: 0.0, max: 1.0, step: 0.05 },
    { key: "max_centroid_match_dist", label: "Max Centroid Match Dist", min: 0.1, max: 1.0, step: 0.05 },
    { key: "max_avg_angle_error", label: "Max Avg Angle Error", min: 0.1, max: 1.5, step: 0.05 },
    { key: "max_centroid_error", label: "Max Centroid Shift", min: 0.05, max: 0.5, step: 0.01 },
    { key: "max_local_error", label: "Max Local Shape Error", min: 0.05, max: 0.6, step: 0.01 },
];

let engine = null;
let config = null;
let currentCharInfo = null;
let strokes = [];
let activeStroke = null;

const canvas = document.getElementById("draw-canvas");
const ctx = canvas.getContext("2d");
const statusText = document.getElementById("status-text");

async function bootstrap() {
    await init();
    config = GraderEngine.default_config();
    renderSliders();

    const resp = await fetch("../../data/hanzi_refs.bin");
    if (!resp.ok) {
        statusText.textContent = "Error: Could not fetch ../../data/hanzi_refs.bin";
        return;
    }
    const bytes = new Uint8Array(await resp.arrayBuffer());
    engine = new GraderEngine(bytes);

    statusText.textContent = `Loaded ${engine.character_count()} characters`;
    document.getElementById("btn-export-bin").disabled = false;
    loadCharacter("土");
}

function loadCharacter(ch) {
    if (!engine || !ch) return;
    try {
        currentCharInfo = engine.get_character_info(ch);
        renderGuideSvg();
        clearCanvas();
    } catch (err) {
        alert(err);
    }
}

function renderGuideSvg() {
    const guide = document.getElementById("guide-svg");
    const paths = currentCharInfo.outline_svgs
        .map((d) => `<path d="${d}" fill="#2f3640" />`)
        .join("");
    guide.innerHTML = `<g transform="scale(1, -1) translate(0, -900)">${paths}</g>`;
}

function renderSliders() {
    const container = document.getElementById("sliders-container");
    container.innerHTML = "";

    for (const spec of SLIDER_SPECS) {
        const row = document.createElement("div");
        row.className = "slider-row";

        const valSpan = document.createElement("span");
        valSpan.textContent = config[spec.key].toFixed(2);

        const header = document.createElement("header");
        header.innerHTML = `<span>${spec.label}</span>`;
        header.appendChild(valSpan);

        const input = document.createElement("input");
        input.type = "range";
        input.min = spec.min;
        input.max = spec.max;
        input.step = spec.step;
        input.value = config[spec.key];

        input.addEventListener("input", () => {
            config[spec.key] = parseFloat(input.value);
            valSpan.textContent = config[spec.key].toFixed(2);
            if (strokes.length > 0) runGrade();
        });

        row.append(header, input);
        container.appendChild(row);
    }
}

function getCanvasPoint(e) {
    const rect = canvas.getBoundingClientRect();
    return {
        x: ((e.clientX - rect.left) / rect.width) * 1024,
        y: ((e.clientY - rect.top) / rect.height) * 1024,
    };
}

canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    activeStroke = [getCanvasPoint(e)];
    strokes.push(activeStroke);
    redrawCanvas();
});

canvas.addEventListener("pointermove", (e) => {
    if (!activeStroke) return;
    activeStroke.push(getCanvasPoint(e));
    redrawCanvas();
});

canvas.addEventListener("pointerup", () => {
    activeStroke = null;
});

function redrawCanvas() {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.lineWidth = 6;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.strokeStyle = "#2f3640";

    for (const stroke of strokes) {
        if (stroke.length === 0) continue;
        ctx.beginPath();
        stroke.forEach((pt, idx) => {
            const cx = (pt.x / 1024) * canvas.width;
            const cy = (pt.y / 1024) * canvas.height;
            if (idx === 0) ctx.moveTo(cx, cy);
            else ctx.lineTo(cx, cy);
        });
        ctx.stroke();
    }
}

function clearCanvas() {
    strokes = [];
    redrawCanvas();
    document.getElementById("feedback-svg").innerHTML = "";
    document.getElementById("error-list").innerHTML = "";
    document.getElementById("grade-badge").textContent = "—";
    document.getElementById("grade-badge").className = "";
}

function runGrade() {
    if (!engine || !currentCharInfo) return;
    try {
        const resp = engine.grade_word(currentCharInfo.character, strokes, config);
        renderFeedback(resp);
    } catch (err) {
        alert(err);
    }
}

function renderFeedback(resp) {
    const badge = document.getElementById("grade-badge");
    const errorList = document.getElementById("error-list");
    const feedbackSvg = document.getElementById("feedback-svg");
    errorList.innerHTML = "";

    const outlines = resp.outline_svgs[0] || [];
    const strokeColors = new Array(outlines.length).fill("#2ecc71");
    const items = [];

    if (resp.result === "Matched") {
        badge.textContent = "Matched!";
        badge.className = "badge-pass";
    } else if (resp.result.ImmediateFail) {
        badge.textContent = "Immediate Fail";
        badge.className = "badge-fail";
        strokeColors.fill("#e74c3c");

        const fail = resp.result.ImmediateFail;
        if (fail.IncorrectStrokeCount) {
            items.push({
                text: `Stroke count mismatch: expected ${fail.IncorrectStrokeCount.expected}, got ${fail.IncorrectStrokeCount.actual}`,
                strokes: [],
            });
        } else if (fail.FailedToMatchStroke) {
            items.push({
                text: `Could not match drawn stroke ${fail.FailedToMatchStroke.stroke + 1}`,
                strokes: [],
            });
        }
    } else if (resp.result.FailedMatch) {
        badge.textContent = "Failed Match";
        badge.className = "badge-fail";

        for (const err of resp.result.FailedMatch) {
            if (err.WrongOrder) {
                const { expected, actual } = err.WrongOrder;
                if (strokeColors[expected] !== "#e74c3c") strokeColors[expected] = "#f39c12";
                items.push({
                    text: `Order: Expected stroke ${expected + 1}, drawn at position ${actual + 1}`,
                    strokes: [expected],
                    isOrder: true,
                });
            } else if (err.StrokeError) {
                const { stroke, error } = err.StrokeError;
                strokeColors[stroke] = "#e74c3c";
                if (error.WrongDirection) {
                    items.push({
                        text: `Stroke ${stroke + 1}: Wrong direction (angle error: ${error.WrongDirection.angle_error.toFixed(2)})`,
                        strokes: [stroke],
                        showArrow: true,
                    });
                } else if (error.ShiftedTooFar) {
                    items.push({
                        text: `Stroke ${stroke + 1}: Shifted too far (dist: ${error.ShiftedTooFar.shift_dist.toFixed(2)})`,
                        strokes: [stroke],
                    });
                } else if (error.IncorrectShape) {
                    items.push({
                        text: `Stroke ${stroke + 1}: Incorrect shape (local error: ${error.IncorrectShape.local_error.toFixed(2)})`,
                        strokes: [stroke],
                    });
                }
            }
        }
    }

    const pathsHtml = outlines
        .map((d, idx) => `<path id="out-stroke-${idx}" d="${d}" fill="${strokeColors[idx]}" />`)
        .join("");

    feedbackSvg.innerHTML = `
        <defs>
        <marker id="arrowhead" markerWidth="6" markerHeight="6" refX="4" refY="3" orient="auto">
            <polygon points="0 0, 6 3, 0 6" fill="#2f3640" />
        </marker>
        </defs>
        <g transform="scale(1, -1) translate(0, -900)">${pathsHtml}</g>
        <g id="highlight-layer"></g>
    `;

    for (const item of items) {
        const li = document.createElement("li");
        li.textContent = item.text;
        if (item.isOrder) li.classList.add("order-err");

        li.addEventListener("mouseenter", () => highlightStrokes(item.strokes, item.showArrow));
        li.addEventListener("mouseleave", () => highlightStrokes([], false));
        errorList.appendChild(li);
    }
}

function highlightStrokes(indices, showArrow) {
    const layer = document.getElementById("highlight-layer");
    if (!layer || !currentCharInfo) return;
    layer.innerHTML = "";
    if (!showArrow) return;
    for (const idx of indices) {
        const median = currentCharInfo.medians[idx];
        if (!median || median.length < 2) continue;
        const pts = median.map((p) => `${ p.x }, ${ p.y }`).join(" ");
        layer.innerHTML += `<polyline points="${pts}" fill="none" stroke="#2f3640" stroke-width="14" stroke-linecap="round" stroke-linejoin="round" marker-end="url(#arrowhead)" />`;
    }
}

document.getElementById("btn-load-char").addEventListener("click", () => {
    const ch = [...document.getElementById("target-input").value.trim()][0];
    if (ch) loadCharacter(ch);
});

document.getElementById("toggle-ghost").addEventListener("change", (e) => {
    document.getElementById("guide-svg").classList.toggle("hidden", !e.target.checked);
});

document.getElementById("btn-undo").addEventListener("click", () => {
    strokes.pop();
    redrawCanvas();
});

document.getElementById("btn-clear").addEventListener("click", clearCanvas);

document.getElementById("btn-grade").addEventListener("click", runGrade);

document.getElementById("btn-reset-config").addEventListener("click", () => {
    config = GraderEngine.default_config();
    renderSliders();
    if (strokes.length > 0) runGrade();
});

document.getElementById("btn-export-bin").addEventListener("click", () => {
    const bytes = engine.export_bin();
    const blob = new Blob([bytes], { type: "application/octet-stream" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "hanzi_refs.bin";
    a.click();
    URL.revokeObjectURL(url);
});

bootstrap();