// Word statistics: total words, unique words, longest word, top 10 words.
const fs = require("fs");

// Same as the char loop: lowercase first, then runs of single a–z code units.
const tokenize = (text) => text.toLowerCase().match(/[a-z]+/g) ?? [];

function countWords(words) {
  const counts = new Map(); // keeps first-seen order, like the old pairs array
  for (const w of words) counts.set(w, (counts.get(w) ?? 0) + 1);
  return [...counts];
}

// Strict ">" keeps the first word of the maximum length, as before.
const longestWord = (pairs) => pairs.reduce((best, [w]) => (w.length > best.length ? w : best), "");

const topWords = (pairs, n) =>
  [...pairs].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0)).slice(0, n);

function main() {
  const file = process.argv[2];
  if (file === undefined) {
    console.error("usage: wordstats.js FILE");
    process.exit(2);
  }
  const words = tokenize(fs.readFileSync(file, "utf8"));
  const pairs = countWords(words);
  console.log(`total words: ${words.length}`);
  console.log(`unique words: ${pairs.length}`);
  console.log(`longest word: ${longestWord(pairs)}`);
  console.log("top 10:");
  for (const [w, c] of topWords(pairs, 10)) console.log(`  ${w} ${c}`);
}

main();
