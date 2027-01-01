//! The last thing that is done with a web: the best known words of two families settle whether all the others are akin, see [`crate::related::heads`].
//! It comes after the one of [`super::elsewhere`], for these are the words that other languages have something to say of.

use super::elsewhere::With;
use super::*;
use crate::related::{
    heads::{Close, Heads},
    web::{self, Blocks, BY_FAMILIES},
};
use std::collections::VecDeque;

/// Where the work is. It goes from web to web, and twice through the rows of each in several steps: first all of them are settled, then they are written,
/// for what a row can do without hangs on the others.
pub(super) struct Settling {
    left: VecDeque<String>,
    all: usize,
    now: Option<(String, Arc<Web>, Heads, Vec<Blocks>, usize)>,
    /// How much memory the smallest one needs that there was too little for.
    pub(super) wants: u64,
}
/// So many blocks of rows are written in one step.
const BLOCKS: usize = 4096;
/// What the work takes at most for each byte of the web. Measured with 287 dictionaries, see docs/SHARED.md.
const TAKES: u64 = 4;
impl Settling {
    /// How much memory the web takes that it is at.
    pub(super) fn needs(&self) -> u64 {
        self.now.as_ref().map_or(0, |n| TAKES * n.1.bytes())
    }
    /// How much of it is done.
    pub(super) fn part(&self) -> f64 {
        let now = self.now.as_ref().map_or(0.0, |(_, web, _, _, at)| 1.0 - *at as f64 / (2 * web.blocks()).max(1) as f64);
        1.0 - (self.left.len() as f64 + now) / self.all.max(1) as f64
    }
}
impl Engine {
    /// The webs that this has not been done with yet, if there are any. None at all with the knob `settle:0`: the trees for it are taught on such webs.
    pub(super) fn settle_begin(&self, langs: Vec<String>) -> Option<Settling> {
        if net::knob("settle", 1.0) == 0.0 {
            return None;
        }
        let left: VecDeque<String> = langs.into_iter().filter(|l| self.web_file(l).is_some_and(|w| w.by & BY_FAMILIES == 0)).collect();
        (!left.is_empty()).then(|| Settling { all: left.len(), left, now: None, wants: 0 })
    }
    /// Does the next piece and answers whether there was one. A web that there is too little memory for stays as it is, and so does one that cannot be read.
    pub(super) fn settle_on(&self, s: &mut Settling, with: &With) -> Result<bool> {
        let Some((lang, web, heads, rows, at)) = &mut s.now else {
            let Some(lang) = s.left.pop_front() else { return Ok(false) };
            let need = TAKES * self.store.size(&steps::name_of(&lang));
            if self.spare().is_some_and(|room| room < need) {
                s.wants = if s.wants == 0 { need } else { s.wants.min(need) };
            } else if (with.trees)(&lang).is_some() && (with.begins)(&format!("families of {lang}"))? {
                let web = self.web_file(&lang).map(Arc::new);
                s.now = web.and_then(|web| Some((lang, web.clone(), Heads::read(&web, with.threads)?, vec![], 0)));
            }
            return Ok(true);
        };
        let Some(trees) = (with.trees)(lang) else { return Ok(true) };
        let all = web.blocks();
        if *at < all {
            let some = *at..(*at + BLOCKS).min(all);
            *at = some.end;
            let words = |block: usize| (block * web::BLOCK).min(web.len());
            heads.settle(words(some.start)..words(some.end), trees, with.threads);
            return Ok(true);
        }
        let some = *at - all..(*at - all + BLOCKS).min(all);
        *at = all + some.end;
        let Some(new) = web.again(some, with.threads, true, |_, _| (), Close::default, |near, w, c, _, _| heads.kept(w, c, near)) else {
            s.now = None;
            return Ok(true);
        };
        rows.push(new);
        if *at == 2 * all {
            // The new web takes as much room as the rest.
            let Some((lang, web, _, rows, _)) = s.now.take() else { return Ok(true) };
            (with.put)(&lang, &web.with(rows, web.by | BY_FAMILIES)?)?;
            done(&format!("{lang}: the best known words have settled it"));
        }
        Ok(true)
    }
}
