// Word statistics: total words, unique words, longest word, top 10 words.
const fs = require("fs");

function tokenize(text) {
  var lower = text.toLowerCase();
  var words = [];
  var current = "";
  for (var i = 0; i < lower.length; i++) {
    var ch = lower[i];
    if (ch >= "a" && ch <= "z") {
      current = current + ch;
    } else {
      if (current.length > 0) {
        words.push(current);
      }
      current = "";
    }
  }
  if (current.length > 0) {
    words.push(current);
  }
  return words;
}

function countWords(words) {
  var pairs = [];
  for (var i = 0; i < words.length; i++) {
    var found = false;
    for (var j = 0; j < pairs.length; j++) {
      if (pairs[j][0] === words[i]) {
        pairs[j][1] = pairs[j][1] + 1;
        found = true;
        break;
      }
    }
    if (found === false) {
      pairs.push([words[i], 1]);
    }
  }
  return pairs;
}

function longestWord(pairs) {
  var longest = "";
  for (var i = 0; i < pairs.length; i++) {
    if (pairs[i][0].length > longest.length) {
      longest = pairs[i][0];
    }
  }
  return longest;
}

function topWords(pairs, n) {
  var copy = pairs.slice();
  copy.sort(function (a, b) {
    if (b[1] !== a[1]) {
      return b[1] - a[1];
    }
    if (a[0] < b[0]) {
      return -1;
    }
    if (a[0] > b[0]) {
      return 1;
    }
    return 0;
  });
  var result = [];
  for (var i = 0; i < n && i < copy.length; i++) {
    result.push(copy[i]);
  }
  return result;
}

function main() {
  var file = process.argv[2];
  if (file === undefined) {
    console.error("usage: wordstats.js FILE");
    process.exit(2);
  }
  var text = fs.readFileSync(file, "utf8");
  var words = tokenize(text);
  var pairs = countWords(words);
  console.log("total words: " + words.length);
  console.log("unique words: " + pairs.length);
  console.log("longest word: " + longestWord(pairs));
  console.log("top 10:");
  var top = topWords(pairs, 10);
  for (var i = 0; i < top.length; i++) {
    console.log("  " + top[i][0] + " " + top[i][1]);
  }
}

main();
