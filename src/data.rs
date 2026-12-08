//! Content types. Every bilingual string is stored as [english, chinese].
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Default)]
pub struct Bi(pub String, pub String);

#[derive(Deserialize)]
pub struct Cv { pub stages: Vec<CvStage>, pub res: HashMap<String, CvRes> }
#[derive(Deserialize)]
pub struct CvStage {
    pub id: String, pub n: usize, pub t: Bi, pub time: Bi, pub goal: Bi, pub project: Option<Bi>,
    pub quiz: Vec<Qa>, pub res: Vec<String>, pub asm: Option<Asm>, pub lessons: Vec<Lesson>,
}
#[derive(Deserialize)]
pub struct Qa { pub q: Bi, pub a: Bi }
#[derive(Deserialize)]
pub struct Asm { pub steps: Vec<Bi>, pub lang: String, pub code: String }
#[derive(Deserialize)]
pub struct Lesson {
    pub id: String, pub t: Bi, pub why: Bi, pub list: Option<Vec<Bi>>, pub math: Option<String>, pub demo: Option<String>,
    pub lang: Option<String>, pub code: Option<String>, pub task: Option<Bi>, pub ctx: Option<Bi>,
}
#[derive(Deserialize)]
pub struct CvRes { pub name: String, pub src: String, pub note: Bi, pub url: String }

#[derive(Deserialize)]
pub struct MathIndex { pub stages: Vec<StageMeta> }
#[derive(Deserialize)]
pub struct StageMeta {
    pub id: String, pub track: String, pub title: Bi, pub why: Bi, #[serde(default)] pub prereqs: Vec<String>,
    pub hours_min: u32, pub hours_max: u32, pub timing: String, pub topics: Vec<TopicMeta>,
}
#[derive(Deserialize)]
pub struct TopicMeta { pub id: String, pub title: Bi }
#[derive(Deserialize)]
pub struct MathStage {
    pub id: String, pub title: Bi, pub why: Bi, pub hours_min: u32, pub hours_max: u32, pub topics: Vec<Topic>,
    #[serde(default)] pub fx: HashMap<String, Formula>, #[serde(default)] pub sx: HashMap<String, Symbol>,
}
#[derive(Deserialize)]
pub struct Topic {
    pub id: String, pub title: Bi, #[serde(default)] pub explain: Bi, #[serde(default)] pub why: Bi,
    #[serde(default)] pub formulas: Vec<String>, #[serde(default)] pub mistakes: Vec<Bi>,
    #[serde(default)] pub quiz: Vec<Quiz>, #[serde(default)] pub resources: Vec<Res>,
}
#[derive(Deserialize)]
pub struct Quiz { pub prompt: Bi, pub choices: Vec<Bi>, pub answer: usize, #[serde(default)] pub explain: Bi }
#[derive(Deserialize)]
pub struct Res { pub title: String, pub url: String, #[serde(default)] pub lang: String }
#[derive(Deserialize)]
pub struct Formula {
    #[serde(default)] pub id: String,
    pub latex: String, pub name: Bi, #[serde(default)] pub plain: Bi, #[serde(default)] pub symbols: Vec<String>, pub example: Option<Example>,
}
#[derive(Deserialize)]
pub struct Example { pub question: Bi, #[serde(default)] pub steps: Vec<Bi>, #[serde(default)] pub answer: Bi }
#[derive(Deserialize)]
pub struct Symbol { #[serde(default)] pub id: String, #[serde(default)] pub say: Bi, pub latex: String, pub name: Bi, #[serde(default)] pub meaning: Bi, pub unit: Option<Unit> }
#[derive(Deserialize)]
pub struct Unit { #[serde(default)] pub symbol: String, #[serde(default)] pub name: Bi }

/// Every lesson and topic id, so progress can be totalled without loading a whole track.
#[derive(Deserialize)]
pub struct Manifest { pub cv: Vec<String>, pub math: Vec<String>, #[serde(default)] pub mech: Vec<String>, pub cv_stages: usize, pub math_stages: usize }

#[derive(Deserialize)]
pub struct SheetIndex { pub stages: Vec<SheetMeta> }
#[derive(Deserialize)]
pub struct SheetMeta { pub id: String, pub title: Bi, pub track: String, pub n: usize }
#[derive(Deserialize)]
pub struct Sheet { pub topics: Vec<SheetTopic>, #[serde(default)] pub sx: HashMap<String, Symbol> }
#[derive(Deserialize)]
pub struct SheetTopic { pub title: Bi, pub fx: Vec<Formula> }
#[derive(Deserialize)]
pub struct SymBook { pub groups: Vec<SymGroup> }
#[derive(Deserialize)]
pub struct SymGroup { pub title: Bi, pub items: Vec<Symbol> }

// ---- Mechatronics ----
#[derive(Deserialize)]
pub struct MechIndex {
    pub programs: Vec<Prog>, pub mods: HashMap<String, ModMeta>, pub order: Vec<String>, pub topics: Vec<MTopicMeta>,
    pub nc: HashMap<String, usize>, pub nq: HashMap<String, usize>,
}
#[derive(Deserialize)]
pub struct Prog { pub inst: Bi, pub name: Bi, pub status: String, #[serde(default)] pub note: Bi, pub terms: Vec<Term> }
#[derive(Deserialize)]
pub struct Term { pub name: Bi, pub mods: Vec<String> }
#[derive(Deserialize)]
pub struct ModMeta { pub name: Bi, pub code: String }
#[derive(Deserialize)]
pub struct MTopicMeta { pub id: String, #[serde(rename = "mod")] pub module: String, pub wk: String, pub title: Bi }
#[derive(Deserialize)]
pub struct MTopic {
    pub id: String, #[serde(rename = "mod")] pub module: String, pub wk: String, pub title: Bi,
    pub sections: Vec<Sec>, pub terms: Vec<Bi>, pub worked: Vec<Worked>, pub recap: Vec<Recap>,
}
#[derive(Deserialize)]
pub struct Sec { pub h: Bi, pub b: Bi, #[serde(default)] pub x: bool }
#[derive(Deserialize)]
pub struct Worked { pub q: Bi, pub s: Bi, #[serde(default)] pub x: bool }
#[derive(Deserialize)]
pub struct Recap { pub q: Bi, pub a: Bi }
#[derive(Deserialize)]
pub struct Card { pub id: String, pub t: String, pub q: Bi, pub a: Bi, #[serde(default)] pub term: bool }
#[derive(Deserialize)]
pub struct MQ { pub t: String, pub q: Bi, pub o: Vec<Bi>, pub a: usize, pub x: Bi, pub fig: Option<String> }
#[derive(Deserialize)]
pub struct FxGroup { pub g: Bi, pub items: Vec<FxItem> }
#[derive(Deserialize)]
pub struct FxItem {
    pub title: Bi, pub html: Bi, pub syms: Vec<(String, Bi, String)>, pub why: Bi, pub ex: Bi, pub tips: Vec<Bi>, pub topic: Option<String>,
}
