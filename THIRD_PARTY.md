# Third-party work

**lsd2dsl** by Vladimir Mokhovikov (nongeneric), https://github.com/nongeneric/lsd2dsl, MIT licence.
`crates/core/src/formats/lsd.rs`, `bits.rs` and the archive layout in `lsa.rs` are a Rust port
of its decoder, and the
files in `crates/core/tests/fixtures/lsd` come from its test suite. Licence text:
`crates/core/tests/fixtures/lsd/LICENSE`.

**pl_mpeg** by Dominic Szablewski, https://github.com/phoboslab/pl_mpeg, MIT licence.
`ui/src/lib/film.ts`, `film-sound.ts` and `film-tables.ts` are a TypeScript port of its decoders; that of the
sound goes back to kjmp2 by Martin J. Fiedler. Licence text: `third_party/pl_mpeg/LICENSE`.

Rust and npm dependencies keep their own licences. All of them are compatible with the GNU GPL 3;
the list and the texts are in `ui/public/licenses.txt`, which is also in the app under
"Settings → History and data → About the app". `node scripts/licenses.mjs` writes it anew.

The layout of Babylon files was looked up in the documentation and source of pyglossary
(GPL); `bgl.rs` is our own code.
The layout of Slob files is documented by its author, Igor Tkach, at https://github.com/itkach/slob;
`slob.rs` is our own code, and its test files were made by pyglossary.

Our own code too, with what is known about these formats from others:
- ZIM: https://wiki.openzim.org/wiki/ZIM_file_format. The files in `crates/core/tests/fixtures/zim` come
  from https://github.com/openzim/zim-testing-suite and hold a part of the Belarusian Wikibooks (CC BY-SA 3.0,
  its authors are named in the articles).
- Aard: the documentation of aardtools by Igor Tkach.
- SDict: the Perl modules of Alexey Semenoff; `crates/core/tests/fixtures/sdict/test.dct` is the test
  file of these modules (the same licence as Perl).
- Lingoes: lingoes-extractor by Xiaoyun Zhu (MIT) and kdictionary-lingoes by Symeon Huang (GPL-3.0-or-later).
- EPWING and Electronic Book: the EB library by Motoyuki Kasahara (BSD). The book in
  `crates/core/tests/fixtures/epwing` is our own, made with FreePWING and packed by ebzip.

Not used: lingvoreader / lsdreader. It is published without a licence.
