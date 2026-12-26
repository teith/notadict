# Third-party work

**lsd2dsl** by Vladimir Mokhovikov (nongeneric), https://github.com/nongeneric/lsd2dsl, MIT licence.
`crates/core/src/formats/lsd.rs`, `bits.rs` and the archive layout in `lsa.rs` are a Rust port
of its decoder, and the
files in `crates/core/tests/fixtures/lsd` come from its test suite. Licence text:
`crates/core/tests/fixtures/lsd/LICENSE`.

Rust and npm dependencies keep their own licences. All of them are compatible with the GNU GPL 3;
the list and the texts are in `ui/public/licenses.txt`, which is also in the app under
"Settings → History and data → About the app". `node scripts/licenses.mjs` writes it anew.

The layout of Babylon files was looked up in the documentation and source of pyglossary
(GPL); `bgl.rs` is our own code.
The layout of Slob files is documented by its author, Igor Tkach, at https://github.com/itkach/slob;
`slob.rs` is our own code, and its test files were made by pyglossary.

Not used: lingvoreader / lsdreader. It is published without a licence.
