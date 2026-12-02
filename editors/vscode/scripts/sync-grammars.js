// Copies the TextMate grammars from ../textmate, the one place they are
// kept, to syntaxes/, where package.json and `vsce package` read them.
'use strict';
const fs = require('fs');
const path = require('path');

const from = path.join(__dirname, '..', '..', 'textmate');
const to = path.join(__dirname, '..', 'syntaxes');
fs.mkdirSync(to, { recursive: true });
for (const f of ['ljos.tmLanguage.json', 'lts.tmLanguage.json', 'ljos-dialect.injection.tmLanguage.json']) {
  fs.copyFileSync(path.join(from, f), path.join(to, f));
}
console.log(`synced the grammars into ${to}`);
