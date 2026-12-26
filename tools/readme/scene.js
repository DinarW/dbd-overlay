// A foggy forest at night with a tower, drawn the same way every time.

function randomFrom(seed) {
  let value = seed;
  return () => {
    value = (value * 16807) % 2147483647;
    return value / 2147483647;
  };
}

function branch(pen, random, x, y, angle, length, width) {
  if (width < 0.7 || length < 5) return;
  const endX = x + Math.cos(angle) * length;
  const endY = y + Math.sin(angle) * length;
  const thin = width * 0.66;
  const sideX = -Math.sin(angle) / 2;
  const sideY = Math.cos(angle) / 2;
  pen.beginPath();
  pen.moveTo(x + sideX * width, y + sideY * width);
  pen.lineTo(endX + sideX * thin, endY + sideY * thin);
  pen.arc(endX, endY, thin / 2, angle + Math.PI / 2, angle - Math.PI / 2, true);
  pen.lineTo(x - sideX * width, y - sideY * width);
  pen.fill();
  const twigs = random() < 0.35 ? 3 : 2;
  for (let index = 0; index < twigs; index += 1) {
    const turn = (random() - 0.5) * 1.5;
    branch(pen, random, endX, endY, angle + turn, length * (0.62 + random() * 0.22), thin);
  }
}

function tree(pen, random, x, ground, size) {
  const lean = -Math.PI / 2 + (random() - 0.5) * 0.12;
  branch(pen, random, x, ground, lean, size * 0.34, size * 0.05);
}

function fog(pen, y, height, color, strength) {
  const paint = pen.createLinearGradient(0, y - height, 0, y + height);
  paint.addColorStop(0, `rgb(${color} / 0)`);
  paint.addColorStop(0.55, `rgb(${color} / ${strength})`);
  paint.addColorStop(1, `rgb(${color} / 0)`);
  pen.fillStyle = paint;
  pen.fillRect(0, y - height, 1600, 2 * height);
}

function glow(pen, x, y, radius, color, strength) {
  const paint = pen.createRadialGradient(x, y, 0, x, y, radius);
  paint.addColorStop(0, `rgb(${color} / ${strength})`);
  paint.addColorStop(0.4, `rgb(${color} / ${strength * 0.35})`);
  paint.addColorStop(1, `rgb(${color} / 0)`);
  pen.fillStyle = paint;
  pen.fillRect(x - radius, y - radius, 2 * radius, 2 * radius);
}

/** A mine's winding tower with a hut beside it. */
function tower(pen, x, ground, color) {
  pen.fillStyle = color;
  pen.strokeStyle = color;
  pen.lineWidth = 9;
  const top = ground - 430;
  pen.beginPath();
  for (const [from, to] of [
    [-86, -44],
    [86, 44],
  ]) {
    pen.moveTo(x + from, ground);
    pen.lineTo(x + to, top + 90);
  }
  for (const [low, high] of [
    [0, 110],
    [110, 215],
    [215, 310],
  ]) {
    const wide = 86 - (42 * low) / 340;
    const narrow = 86 - (42 * high) / 340;
    pen.moveTo(x - wide, ground - low);
    pen.lineTo(x + narrow, ground - high);
    pen.moveTo(x + wide, ground - low);
    pen.lineTo(x - narrow, ground - high);
    pen.moveTo(x - narrow, ground - high);
    pen.lineTo(x + narrow, ground - high);
  }
  pen.stroke();
  pen.fillRect(x - 74, top + 26, 148, 92);
  pen.beginPath();
  pen.moveTo(x - 92, top + 30);
  pen.lineTo(x, top - 34);
  pen.lineTo(x + 92, top + 30);
  pen.fill();
  pen.fillRect(x + 70, ground - 128, 190, 130);
  pen.beginPath();
  pen.moveTo(x + 52, ground - 122);
  pen.lineTo(x + 92, ground - 182);
  pen.lineTo(x + 278, ground - 122);
  pen.fill();
}

export function drawScene(canvas) {
  const pen = canvas.getContext("2d");
  const random = randomFrom(20);
  pen.lineCap = "round";
  pen.scale(canvas.width / 1600, canvas.height / 900);

  const sky = pen.createLinearGradient(0, 0, 0, 900);
  sky.addColorStop(0, "#080c14");
  sky.addColorStop(0.62, "#2b3a4a");
  sky.addColorStop(1, "#0c1119");
  pen.fillStyle = sky;
  pen.fillRect(0, 0, 1600, 900);
  glow(pen, 640, 330, 620, "142 170 190", 0.36);
  glow(pen, 640, 250, 74, "232 241 246", 0.95);

  const rows = [
    { color: "#2b3947", ground: 640, size: 300, count: 26 },
    { color: "#1f2b38", ground: 680, size: 400, count: 15 },
  ];
  for (const { color, ground, size, count } of rows) {
    pen.fillStyle = color;
    for (let index = 0; index < count; index += 1) {
      const x = ((index + random()) / count) * 1600;
      tree(pen, random, x, ground + random() * 20, size * (0.7 + random() * 0.6));
    }
    fog(pen, ground, 210, "92 116 134", 0.4);
  }

  tower(pen, 860, 712, "#121a24");
  glow(pen, 860, 352, 90, "255 190 110", 0.5);
  glow(pen, 1040, 655, 150, "255 176 92", 0.55);
  pen.fillStyle = "#ffd59a";
  pen.fillRect(846, 340, 28, 34);
  pen.fillRect(1012, 636, 26, 32);
  pen.fillRect(1052, 636, 26, 32);
  fog(pen, 720, 130, "78 100 118", 0.42);

  pen.fillStyle = "#090d14";
  pen.beginPath();
  pen.moveTo(0, 790);
  for (let x = 0; x <= 1600; x += 40) pen.lineTo(x, 776 + Math.sin(x / 170) * 14 + random() * 7);
  pen.lineTo(1600, 900);
  pen.lineTo(0, 900);
  pen.fill();
  for (const [x, size] of [
    [70, 900],
    [330, 620],
    [1330, 700],
    [1545, 980],
  ]) {
    tree(pen, random, x, 800, size);
  }
  const edge = pen.createRadialGradient(800, 420, 480, 800, 450, 1050);
  edge.addColorStop(0, "rgb(5 8 13 / 0)");
  edge.addColorStop(1, "rgb(5 8 13 / 0.7)");
  pen.fillStyle = edge;
  pen.fillRect(0, 0, 1600, 900);
}
