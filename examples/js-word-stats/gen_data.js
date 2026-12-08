// Generate a deterministic text.txt for the demo (same file every time).
const fs = require("fs");

let seed = 7;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const vocab = "the quick brown fox jumps over lazy dog rust python code fast safe small loop map set array string memory speed test proof behaviour optimise compact".split(" ");
const words = Array.from({ length: 2000 }, (_, i) => vocab[Math.floor(rand() * vocab.length)] + (rand() < 0.3 ? String.fromCharCode(97 + (i % 26)) : ""));

const parts = [];
for (let i = 0; i < 60000; i++) {
  const w = words[Math.floor(rand() * words.length)];
  parts.push(rand() < 0.1 ? w[0].toUpperCase() + w.slice(1) : w);
  parts.push(rand() < 0.08 ? ".\n" : rand() < 0.1 ? ", " : " ");
}
fs.writeFileSync("text.txt", parts.join(""));
