//! Pure-Rust 256-d INT8 MRL semantic feature embeddings and 3-signal Hybrid GraphRAG retrieval.
//!
//! Combines:
//! 1. SQLite FTS5 BM25 lexical search
//! 2. 256-dimensional signed INT8 quantized cosine similarity KNN
//! 3. 1-hop `LinkGraph` neighborhood boost
//!
//! Signals are fused with Reciprocal Rank Fusion (`k = 60`) and reranked with Stage-2
//! phrase/lexical overlap scoring. Zero native C vector extensions or ML runtimes required.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::Utc;
use la_model::{BlockKind, HybridHit, LOCAL_EMBED_DIMS};
use la_storage::{
    AiVectorRow, DocBundle, delete_doc_ai_vectors_on_conn, delete_workspace_ai_vectors_on_conn,
    list_ai_vectors_on_conn, list_doc_bundles_from_conn, upsert_ai_vector_on_conn,
};
use rusqlite::{Connection, params};

use crate::error::Result;
use crate::extract::{
    extract_block_text, extract_database_text, extract_doc_meta_text, extract_element_text,
    normalize_whitespace,
};
use crate::index::search;
use crate::links::build_link_graph;

/// Dimensionality of local built-in MRL embeddings.
pub const EMBED_DIMS: usize = LOCAL_EMBED_DIMS;

/// Reciprocal Rank Fusion smoothing constant (`k = 60`).
const RRF_K: f64 = 60.0;

/// Maximum character window for splitting very long block/database texts into citation chunks.
const MAX_CHUNK_CHARS: usize = 700;

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "can", "do", "does", "for", "from",
    "get", "got", "had", "has", "have", "how", "if", "in", "into", "is", "it", "its", "just",
    "may", "me", "more", "most", "my", "no", "not", "of", "on", "or", "our", "out", "over", "she",
    "should", "so", "some", "such", "than", "that", "the", "their", "them", "then", "there",
    "these", "they", "this", "those", "to", "too", "up", "us", "very", "was", "we", "were", "what",
    "when", "where", "which", "who", "why", "will", "with", "would", "you", "your",
];

/// Lightweight domain synonym clusters so paraphrased offline queries retrieve relevant chunks.
const SYNONYM_CLUSTERS: &[(&str, &[&str])] = &[
    ("syn:map", &["mindmap", "mind", "diagram", "graph", "tree", "outline", "branch"]),
    ("syn:board", &["kanban", "board", "task", "tasks", "todo", "ticket", "sprint", "backlog"]),
    ("syn:slides", &["slide", "slides", "deck", "presentation", "keynote", "frame", "frames"]),
    ("syn:db", &["database", "table", "collection", "tracker", "schema", "row", "rows", "column"]),
    ("syn:budget", &["budget", "cost", "spend", "expense", "price", "finance", "money", "currency"]),
    ("syn:due", &["deadline", "overdue", "due", "schedule", "calendar", "timeline", "date"]),
    ("syn:search", &["search", "find", "query", "retrieve", "rag", "fts", "bm25", "semantic"]),
    ("syn:link", &["link", "links", "backlink", "backlinks", "reference", "mention", "wiki", "citation"]),
    ("syn:sync", &["sync", "crdt", "merge", "lamport", "offline", "local", "replica", "conflict"]),
    ("syn:ui", &["paper", "theme", "canvas", "edgeless", "sticky", "note", "notes", "desk", "style"]),
    ("syn:ai", &["ai", "llm", "agent", "model", "embedding", "vector", "prompt", "ollama", "mcp"]),
    ("syn:review", &["review", "margin", "comment", "feedback", "audit", "verify", "warning", "check"]),
    ("syn:save", &["backup", "export", "import", "archive", "zip", "snapshot", "history", "undo"]),
];

fn hash_bytes_64(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ seed;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3_u64);
    }
    // SplitMix64 finalizer for strong bit avalanche across buckets.
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9_u64);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb_u64);
    h ^ (h >> 31)
}

fn add_feature(vec: &mut [f32; EMBED_DIMS], feature: &str, weight: f32) {
    let h = hash_bytes_64(0x9e37_79b9_7f4a_7c15, feature.as_bytes());
    let bucket = (h as usize) % EMBED_DIMS;
    let sign = if (h >> 63) == 0 { 1.0_f32 } else { -1.0_f32 };
    vec[bucket] += sign * weight;
}

/// Lightweight deterministic suffix stemmer (English-focused, safe on Unicode).
#[must_use]
pub fn stem_token(token: &str) -> String {
    if !token.is_ascii() || token.len() <= 3 {
        return token.to_owned();
    }
    for (suffix, replacement) in [
        ("ization", "iz"),
        ("ational", "at"),
        ("fulness", "ful"),
        ("ousness", "ous"),
        ("iveness", "iv"),
        ("ement", ""),
        ("ation", "at"),
        ("ities", "y"),
        ("ment", ""),
        ("ness", ""),
        ("able", ""),
        ("ible", ""),
        ("tion", "t"),
        ("sion", "s"),
        ("ings", ""),
        ("ing", ""),
        ("ies", "y"),
        ("ied", "y"),
        ("ers", ""),
        ("est", ""),
        ("ed", ""),
        ("er", ""),
        ("ly", ""),
    ] {
        if let Some(prefix) = token.strip_suffix(suffix)
            && prefix.len() >= 3
        {
            return format!("{prefix}{replacement}");
        }
    }
    if let Some(prefix) = token.strip_suffix("es")
        && prefix.len() >= 3
        && (prefix.ends_with('s')
            || prefix.ends_with('x')
            || prefix.ends_with('z')
            || prefix.ends_with("ch")
            || prefix.ends_with("sh")
            || prefix.ends_with('o'))
    {
        return prefix.to_owned();
    }
    if let Some(prefix) = token.strip_suffix('s')
        && !prefix.ends_with('s')
        && prefix.len() >= 3
    {
        return prefix.to_owned();
    }
    token.to_owned()
}

/// Tokenize text into lowercase alphanumeric tokens, dropping single-char punctuation noise.
#[must_use]
pub fn tokenize_terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            if cur.chars().count() >= 2 || cur.chars().any(char::is_numeric) {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if !cur.is_empty() && (cur.chars().count() >= 2 || cur.chars().any(char::is_numeric)) {
        out.push(cur);
    }
    out
}

fn is_stopword(token: &str) -> bool {
    STOPWORDS.binary_search(&token).is_ok()
}

fn synonym_tags(token: &str) -> impl Iterator<Item = &'static str> {
    SYNONYM_CLUSTERS
        .iter()
        .filter(move |(_, words)| words.contains(&token))
        .map(|(tag, _)| *tag)
}

/// Compute a deterministic L2-normalized 256-dimensional semantic feature embedding.
///
/// Encodes lowercase unigrams, stemmed tokens, domain synonym clusters, word bigrams,
/// and character trigrams via signed feature hashing.
#[must_use]
pub fn embed_text_local(text: &str) -> [f32; EMBED_DIMS] {
    let mut vec = [0.0_f32; EMBED_DIMS];
    let tokens = tokenize_terms(text);
    let content_tokens: Vec<&str> = tokens
        .iter()
        .map(String::as_str)
        .filter(|t| !is_stopword(t))
        .collect();
    let active_tokens: Vec<&str> = if content_tokens.is_empty() {
        tokens.iter().map(String::as_str).collect()
    } else {
        content_tokens
    };

    let mut seen_synonyms: HashSet<&'static str> = HashSet::new();
    for token in &active_tokens {
        add_feature(&mut vec, &format!("u:{token}"), 2.0);
        let stem = stem_token(token);
        if stem != *token {
            add_feature(&mut vec, &format!("s:{stem}"), 2.0);
        } else {
            add_feature(&mut vec, &format!("s:{token}"), 1.2);
        }
        for syn in synonym_tags(token) {
            if seen_synonyms.insert(syn) {
                add_feature(&mut vec, syn, 1.35);
            }
        }
        let chars: Vec<char> = token.chars().collect();
        if chars.len() >= 4 {
            for win in chars.windows(3) {
                let mut tri = String::with_capacity(14);
                tri.push_str("c:");
                for &c in win {
                    tri.push(c);
                }
                add_feature(&mut vec, &tri, 0.45);
            }
        }
    }

    for pair in active_tokens.windows(2) {
        add_feature(&mut vec, &format!("b:{}_{}", pair[0], pair[1]), 1.6);
    }

    l2_normalize(&mut vec);
    vec
}

fn l2_normalize(vec: &mut [f32; EMBED_DIMS]) {
    let norm_sq: f32 = vec.iter().map(|v| v * v).sum();
    if norm_sq <= 1e-12 {
        vec.fill(0.0);
        return;
    }
    let inv_norm = norm_sq.sqrt().recip();
    for v in vec.iter_mut() {
        *v *= inv_norm;
    }
}

/// Symmetrically quantize a float vector to signed INT8 bytes (stored as `Vec<u8>`) + scale factor.
#[must_use]
pub fn quantize_mrl_int8(vec: &[f32]) -> (Vec<u8>, f32) {
    let max_abs = vec.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
    if max_abs <= 1e-12 {
        return (vec![0u8; vec.len()], 0.0);
    }
    let scale = max_abs / 127.0;
    let bytes = vec
        .iter()
        .map(|&v| ((v / scale).round().clamp(-127.0, 127.0) as i8) as u8)
        .collect();
    (bytes, scale)
}

/// Compute cosine similarity between two signed INT8 quantized vectors.
///
/// Returns `0.0` when either vector has zero scale/norm or lengths are empty.
#[must_use]
pub fn cosine_int8(q_vec: &[u8], q_scale: f32, d_bytes: &[u8], d_scale: f32) -> f32 {
    if q_scale <= 0.0 || d_scale <= 0.0 || q_vec.is_empty() || d_bytes.is_empty() {
        return 0.0;
    }
    let len = q_vec.len().min(d_bytes.len());
    let mut dot = 0.0_f64;
    let mut norm_q = 0.0_f64;
    let mut norm_d = 0.0_f64;
    for i in 0..len {
        let q = f64::from(q_vec[i] as i8) * f64::from(q_scale);
        let d = f64::from(d_bytes[i] as i8) * f64::from(d_scale);
        dot += q * d;
        norm_q += q * q;
        norm_d += d * d;
    }
    if norm_q <= 1e-18 || norm_d <= 1e-18 {
        return 0.0;
    }
    (dot / (norm_q.sqrt() * norm_d.sqrt())).clamp(-1.0, 1.0) as f32
}

/// Embed and quantize a single text string directly into `(Vec<u8>, scale)`.
#[must_use]
pub fn embed_and_quantize_local(text: &str) -> (Vec<u8>, f32) {
    let vec = embed_text_local(text);
    quantize_mrl_int8(&vec)
}

fn chunk_text_windows(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = normalize_whitespace(text);
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.chars().count() <= max_chars {
        return vec![trimmed];
    }
    let words: Vec<&str> = trimmed.split(' ').collect();
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < words.len() {
        let mut cur = String::new();
        let mut end = start;
        while end < words.len() {
            let candidate_len = if cur.is_empty() {
                words[end].len()
            } else {
                cur.len() + 1 + words[end].len()
            };
            if candidate_len > max_chars && !cur.is_empty() {
                break;
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(words[end]);
            end += 1;
        }
        if !cur.is_empty() {
            chunks.push(cur);
        }
        if end >= words.len() {
            break;
        }
        // Small word overlap so sentences crossing a split stay retrievable.
        start = end.saturating_sub(12).max(start + 1);
    }
    chunks
}

/// Rebuild 256-d INT8 vector chunks in `ai_vectors` for a single saved [`DocBundle`].
///
/// Trashed documents are removed from `ai_vectors` and return `0`.
pub fn reindex_doc_vectors(conn: &Connection, bundle: &DocBundle) -> Result<usize> {
    let doc = &bundle.doc;
    delete_doc_ai_vectors_on_conn(conn, &doc.id)?;
    if doc.meta.trashed {
        return Ok(0);
    }

    let now = Utc::now();
    let mut stored = 0usize;

    let mut store_chunk =
        |chunk_id: String, block_id: Option<String>, source_kind: &str, text: String| -> Result<()> {
            let clean = normalize_whitespace(&text);
            if clean.is_empty() {
                return Ok(());
            }
            let embed_input = format!("{} {}", doc.meta.title, clean);
            let (vec_int8, vec_scale) = embed_and_quantize_local(&embed_input);
            upsert_ai_vector_on_conn(
                conn,
                &AiVectorRow {
                    chunk_id,
                    workspace_id: doc.workspace_id.clone(),
                    doc_id: doc.id.clone(),
                    block_id,
                    source_kind: source_kind.to_owned(),
                    text: clean,
                    vec_int8,
                    vec_scale,
                    updated_at: now,
                },
            )?;
            stored += 1;
            Ok(())
        };

    // 1. Document header chunk (title, tags, custom properties)
    let (title, meta_body) = extract_doc_meta_text(&doc.meta);
    let header_text = if meta_body.is_empty() {
        title
    } else {
        format!("{title} {meta_body}")
    };
    if !header_text.trim().is_empty() {
        store_chunk(format!("{}:doc", doc.id), None, "doc", header_text)?;
    }

    // 2. Page blocks (also track database_id -> block_id mapping)
    let mut db_block_ids: HashMap<&str, String> = HashMap::new();
    for block in doc.blocks.values() {
        if let BlockKind::Database { database_id } = &block.kind {
            db_block_ids.insert(database_id.as_str(), block.id.clone());
        }
        let text = extract_block_text(block);
        let windows = chunk_text_windows(&text, MAX_CHUNK_CHARS);
        if windows.len() == 1 {
            store_chunk(
                format!("{}:blk:{}", doc.id, block.id),
                Some(block.id.clone()),
                "block",
                windows[0].clone(),
            )?;
        } else {
            for (idx, chunk) in windows.into_iter().enumerate() {
                store_chunk(
                    format!("{}:blk:{}:p{idx}", doc.id, block.id),
                    Some(block.id.clone()),
                    "block",
                    chunk,
                )?;
            }
        }
    }

    // 3. Inline databases
    for db in &bundle.databases {
        let (db_title, db_body) = extract_database_text(db);
        let combined = format!("{db_title} {db_body}");
        let windows = chunk_text_windows(&combined, MAX_CHUNK_CHARS);
        let block_id = db_block_ids.get(db.id.as_str()).cloned();
        if windows.len() == 1 {
            store_chunk(
                format!("{}:db:{}", doc.id, db.id),
                block_id,
                "database",
                windows[0].clone(),
            )?;
        } else {
            for (idx, chunk) in windows.into_iter().enumerate() {
                store_chunk(
                    format!("{}:db:{}:p{idx}", doc.id, db.id),
                    block_id.clone(),
                    "database",
                    chunk,
                )?;
            }
        }
    }

    // 4. Edgeless canvas elements
    for elem in doc.elements.values() {
        let (el_title, el_body) = extract_element_text(elem);
        let combined = format!("{el_title} {el_body}");
        if !combined.trim().is_empty() {
            store_chunk(
                format!("{}:el:{}", doc.id, elem.id),
                None,
                "element",
                combined,
            )?;
        }
    }

    Ok(stored)
}

/// Rebuild 256-d INT8 embeddings for every active document in `workspace_id`.
///
/// Returns `(docs_indexed, chunks_indexed)`.
pub fn reindex_workspace_vectors(conn: &Connection, workspace_id: &str) -> Result<(usize, usize)> {
    delete_workspace_ai_vectors_on_conn(conn, workspace_id)?;
    let bundles = list_doc_bundles_from_conn(conn, workspace_id, false)?;
    let mut chunks = 0usize;
    for bundle in &bundles {
        chunks += reindex_doc_vectors(conn, bundle)?;
    }
    Ok((bundles.len(), chunks))
}

#[derive(Debug, Clone)]
struct Candidate {
    chunk_id: String,
    doc_id: String,
    block_id: Option<String>,
    source_kind: String,
    text: String,
    fts_rank: Option<usize>,
    vec_rank: Option<usize>,
    vec_score: Option<f64>,
}

fn load_active_doc_titles(conn: &Connection, workspace_id: &str) -> Result<BTreeMap<String, String>> {
    let mut stmt = conn.prepare(
        "SELECT id, title FROM docs WHERE workspace_id = ?1 AND is_trashed = 0",
    )?;
    let rows = stmt.query_map(params![workspace_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut out = BTreeMap::new();
    for row in rows {
        let (id, title) = row?;
        out.insert(id, title);
    }
    Ok(out)
}

fn make_plain_snippet(text: &str, max_chars: usize) -> String {
    let clean = text.replace("<mark>", "").replace("</mark>", "");
    let norm = normalize_whitespace(&clean);
    let mut chars = norm.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}...")
    } else {
        head
    }
}

fn compute_lexical_overlap(query: &str, query_stems: &[String], doc_title: &str, text: &str) -> (f64, bool, bool) {
    let q_norm = normalize_whitespace(query).to_lowercase();
    let text_lower = text.to_lowercase();
    let title_lower = doc_title.to_lowercase();
    let exact_phrase = q_norm.len() >= 3 && (text_lower.contains(&q_norm) || title_lower.contains(&q_norm));

    if query_stems.is_empty() {
        return (0.0, exact_phrase, false);
    }

    let doc_stems: HashSet<String> = tokenize_terms(text)
        .into_iter()
        .map(|t| stem_token(&t))
        .collect();
    let title_stems: HashSet<String> = tokenize_terms(doc_title)
        .into_iter()
        .map(|t| stem_token(&t))
        .collect();

    let mut matched = 0usize;
    let mut title_hit = false;
    for qs in query_stems {
        let in_title = title_stems.contains(qs);
        if in_title {
            title_hit = true;
        }
        if doc_stems.contains(qs) || in_title {
            matched += 1;
        }
    }
    let ratio = matched as f64 / query_stems.len() as f64;
    (ratio, exact_phrase, title_hit)
}

/// Execute 3-signal Hybrid GraphRAG retrieval combining:
/// - **FTS5 BM25** full-text ranking
/// - **256-d INT8 Vector Cosine KNN**
/// - **1-hop `LinkGraph` neighborhood boost**
///
/// Fused via Reciprocal Rank Fusion (`k = 60`) and refined by Stage-2 lexical/phrase reranking.
pub fn hybrid_search(
    conn: &Connection,
    workspace_id: &str,
    query: &str,
    scope_doc_id: Option<&str>,
    limit: usize,
    enable_graph_boost: bool,
) -> Result<Vec<HybridHit>> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let q_tokens = tokenize_terms(query);
    if q_tokens.is_empty() {
        return Ok(Vec::new());
    }
    let content_q: Vec<String> = q_tokens
        .into_iter()
        .filter(|t| !is_stopword(t))
        .collect();
    let query_stems: Vec<String> = if content_q.is_empty() {
        tokenize_terms(query).into_iter().map(|t| stem_token(&t)).collect()
    } else {
        let mut seen = HashSet::new();
        content_q
            .iter()
            .map(|t| stem_token(t))
            .filter(|s| seen.insert(s.clone()))
            .collect()
    };

    let doc_titles = load_active_doc_titles(conn, workspace_id)?;
    if doc_titles.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(scope) = scope_doc_id
        && !doc_titles.contains_key(scope)
    {
        return Ok(Vec::new());
    }

    let candidate_k = (limit.saturating_mul(5)).clamp(24, 64);

    // Load vector rows once for both KNN ranking and chunk text enrichment.
    let vector_rows = list_ai_vectors_on_conn(conn, workspace_id, scope_doc_id)?;
    let vec_by_chunk: HashMap<String, &AiVectorRow> = vector_rows
        .iter()
        .map(|row| (row.chunk_id.clone(), row))
        .collect();
    let mut vec_by_doc_block: HashMap<(&str, Option<&str>), &AiVectorRow> = HashMap::new();
    for row in &vector_rows {
        vec_by_doc_block
            .entry((row.doc_id.as_str(), row.block_id.as_deref()))
            .or_insert(row);
    }

    let mut candidates: HashMap<String, Candidate> = HashMap::new();

    // Signal 1: FTS5 BM25
    let fts_hits = search(conn, workspace_id, query, candidate_k.saturating_mul(2))?;
    let mut fts_rank_counter = 0usize;
    let mut fts_seed_docs: Vec<String> = Vec::new();
    for hit in fts_hits {
        if !doc_titles.contains_key(&hit.doc_id) {
            continue;
        }
        if let Some(scope) = scope_doc_id
            && hit.doc_id != scope
        {
            continue;
        }
        fts_rank_counter += 1;
        if fts_seed_docs.len() < 5 && !fts_seed_docs.contains(&hit.doc_id) {
            fts_seed_docs.push(hit.doc_id.clone());
        }

        let (chunk_id, source_kind, text) = if let Some(ref el_id) = hit.element_id {
            let cid = format!("{}:el:{el_id}", hit.doc_id);
            let txt = vec_by_chunk
                .get(&cid)
                .map(|r| r.text.clone())
                .unwrap_or_else(|| make_plain_snippet(&hit.snippet, 400));
            (cid, "element".to_owned(), txt)
        } else if let Some(ref blk_id) = hit.block_id {
            let cid = format!("{}:blk:{blk_id}", hit.doc_id);
            if let Some(row) = vec_by_chunk.get(&cid) {
                (cid, row.source_kind.clone(), row.text.clone())
            } else if let Some(row) = vec_by_doc_block.get(&(hit.doc_id.as_str(), Some(blk_id.as_str()))) {
                (row.chunk_id.clone(), row.source_kind.clone(), row.text.clone())
            } else {
                (cid, "block".to_owned(), make_plain_snippet(&hit.snippet, 400))
            }
        } else {
            let cid = format!("{}:doc", hit.doc_id);
            let txt = vec_by_chunk
                .get(&cid)
                .map(|r| r.text.clone())
                .unwrap_or_else(|| make_plain_snippet(&hit.snippet, 400));
            (cid, "doc".to_owned(), txt)
        };

        let entry = candidates.entry(chunk_id.clone()).or_insert_with(|| Candidate {
            chunk_id,
            doc_id: hit.doc_id.clone(),
            block_id: hit.block_id.clone(),
            source_kind,
            text,
            fts_rank: None,
            vec_rank: None,
            vec_score: None,
        });
        entry.fts_rank = Some(entry.fts_rank.map_or(fts_rank_counter, |r| r.min(fts_rank_counter)));
    }

    // Signal 2: 256-d INT8 Cosine KNN
    let (q_bytes, q_scale) = embed_and_quantize_local(query);
    let mut scored_vecs: Vec<(f32, &AiVectorRow)> = vector_rows
        .iter()
        .filter(|row| doc_titles.contains_key(&row.doc_id))
        .map(|row| (cosine_int8(&q_bytes, q_scale, &row.vec_int8, row.vec_scale), row))
        .filter(|(score, _)| *score > 0.08)
        .collect();
    scored_vecs.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.chunk_id.cmp(&b.1.chunk_id))
    });

    let mut vec_seed_docs: Vec<String> = Vec::new();
    for (idx, (score, row)) in scored_vecs.into_iter().take(candidate_k).enumerate() {
        let rank = idx + 1;
        if vec_seed_docs.len() < 5 && score >= 0.20 && !vec_seed_docs.contains(&row.doc_id) {
            vec_seed_docs.push(row.doc_id.clone());
        }
        let entry = candidates
            .entry(row.chunk_id.clone())
            .or_insert_with(|| Candidate {
                chunk_id: row.chunk_id.clone(),
                doc_id: row.doc_id.clone(),
                block_id: row.block_id.clone(),
                source_kind: row.source_kind.clone(),
                text: row.text.clone(),
                fts_rank: None,
                vec_rank: None,
                vec_score: None,
            });
        entry.vec_rank = Some(rank);
        entry.vec_score = Some(f64::from(score));
    }

    // Fallback: if no candidates came from FTS5 because query is multi-word AND-strict,
    // allow lexical content matches across stored vector chunks when they match content stems.
    if candidates.is_empty() && !vector_rows.is_empty() {
        for row in &vector_rows {
            if !doc_titles.contains_key(&row.doc_id) {
                continue;
            }
            let title = doc_titles.get(&row.doc_id).map(String::as_str).unwrap_or("");
            let (overlap, exact_phrase, _) =
                compute_lexical_overlap(query, &query_stems, title, &row.text);
            if overlap >= 0.5 || exact_phrase {
                let score = f64::from(cosine_int8(&q_bytes, q_scale, &row.vec_int8, row.vec_scale));
                candidates.insert(
                    row.chunk_id.clone(),
                    Candidate {
                        chunk_id: row.chunk_id.clone(),
                        doc_id: row.doc_id.clone(),
                        block_id: row.block_id.clone(),
                        source_kind: row.source_kind.clone(),
                        text: row.text.clone(),
                        fts_rank: None,
                        vec_rank: None,
                        vec_score: Some(score.max(0.0)),
                    },
                );
            }
        }
    }

    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    // Signal 3: 1-hop LinkGraph neighborhood boost
    // Anchor seeds on the strongest preliminary fused hit (or explicit scope_doc_id)
    // so linked neighbors of the true top answer receive a genuine graph boost over
    // identical unlinked documents.
    let mut neighbor_docs: HashSet<String> = HashSet::new();
    let mut seed_docs: HashSet<String> = HashSet::new();
    if enable_graph_boost {
        if let Some(scope) = scope_doc_id {
            seed_docs.insert(scope.to_owned());
        } else {
            let mut best_anchor: Option<(f64, String)> = None;
            for cand in candidates.values() {
                let doc_title = doc_titles
                    .get(&cand.doc_id)
                    .map(String::as_str)
                    .unwrap_or("");
                let (overlap, exact_phrase, title_hit) =
                    compute_lexical_overlap(query, &query_stems, doc_title, &cand.text);
                let mut prelim = cand.vec_score.unwrap_or(0.0) * 0.35 + overlap * 0.45;
                if let Some(fr) = cand.fts_rank {
                    prelim += 10.0 / (RRF_K + fr as f64);
                }
                if let Some(vr) = cand.vec_rank {
                    prelim += 10.0 / (RRF_K + vr as f64);
                }
                if exact_phrase {
                    prelim += 0.35;
                }
                if title_hit {
                    prelim += 0.20;
                }
                match &best_anchor {
                    Some((best_s, best_id))
                        if prelim < *best_s || (prelim == *best_s && cand.doc_id >= *best_id) => {}
                    _ => best_anchor = Some((prelim, cand.doc_id.clone())),
                }
            }
            if let Some((_, anchor_id)) = best_anchor {
                seed_docs.insert(anchor_id);
            }
            if let Some(first_fts) = fts_seed_docs.first() {
                seed_docs.insert(first_fts.clone());
            }
        }
        let _ = vec_seed_docs;
        if !seed_docs.is_empty() {
            let graph = build_link_graph(conn, workspace_id)?;
            for edge in &graph.edges {
                if seed_docs.contains(&edge.source_doc_id) && !seed_docs.contains(&edge.target_doc_id) {
                    neighbor_docs.insert(edge.target_doc_id.clone());
                }
                if seed_docs.contains(&edge.target_doc_id) && !seed_docs.contains(&edge.source_doc_id) {
                    neighbor_docs.insert(edge.source_doc_id.clone());
                }
            }
        }
    }

    // Rank order of graph-boosted candidates for RRF contribution.
    let mut graph_order: Vec<(String, f64)> = candidates
        .values()
        .filter(|c| neighbor_docs.contains(&c.doc_id))
        .map(|c| (c.chunk_id.clone(), c.vec_score.unwrap_or(0.0)))
        .collect();
    graph_order.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let graph_ranks: HashMap<String, usize> = graph_order
        .into_iter()
        .enumerate()
        .map(|(i, (cid, _))| (cid, i + 1))
        .collect();

    let mut hits = Vec::new();
    for cand in candidates.into_values() {
        let doc_title = doc_titles
            .get(&cand.doc_id)
            .cloned()
            .unwrap_or_else(|| "Untitled".to_owned());
        let (overlap, exact_phrase, title_hit) =
            compute_lexical_overlap(query, &query_stems, &doc_title, &cand.text);
        let vs = cand.vec_score.unwrap_or(0.0);

        // Grounding gate: drop weak noise hits so unanswerable queries yield grounded: false.
        let keep = cand.fts_rank.is_some()
            || exact_phrase
            || vs >= 0.22
            || (overlap >= 0.34 && vs >= 0.10)
            || (graph_ranks.contains_key(&cand.chunk_id) && (overlap > 0.0 || vs >= 0.15));
        if !keep {
            continue;
        }

        let mut rrf_score = 0.0_f64;
        if let Some(fr) = cand.fts_rank {
            rrf_score += 1.0 / (RRF_K + fr as f64);
        }
        if let Some(vr) = cand.vec_rank {
            rrf_score += 1.0 / (RRF_K + vr as f64);
        }
        let graph_boost = if let Some(&gr) = graph_ranks.get(&cand.chunk_id) {
            let gb = 0.5 / (RRF_K + gr as f64);
            rrf_score += gb;
            Some((gb * 10.0).min(0.25))
        } else {
            None
        };

        // Stage-2 lexical/phrase overlap reranking
        let mut rerank_score = rrf_score * 10.0 + vs * 0.35 + overlap * 0.45;
        if exact_phrase {
            rerank_score += 0.35;
        }
        if title_hit {
            rerank_score += 0.20;
        }
        if let Some(gb) = graph_boost {
            rerank_score += gb * 0.6;
        }

        hits.push(HybridHit {
            chunk_id: cand.chunk_id,
            doc_id: cand.doc_id,
            doc_title,
            block_id: cand.block_id,
            source_kind: cand.source_kind,
            snippet: make_plain_snippet(&cand.text, 240),
            fts_rank: cand.fts_rank,
            vec_score: cand.vec_score,
            graph_boost,
            rrf_score,
            rerank_score,
        });
    }

    hits.sort_by(|a, b| {
        b.rerank_score
            .total_cmp(&a.rerank_score)
            .then_with(|| b.rrf_score.total_cmp(&a.rrf_score))
            .then_with(|| a.chunk_id.cmp(&b.chunk_id))
    });
    hits.truncate(limit);
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use la_model::{
        Block, Doc, DocMeta, DocMode, RichTextSpan, TextMarks, Viewport, Workspace, WorkspaceMeta,
        WorkspaceSettings,
    };
    use la_storage::Storage;

    use crate::index::{init, reindex_doc};

    fn make_ws(id: &str) -> Workspace {
        let now = Utc::now();
        Workspace {
            id: id.to_owned(),
            meta: WorkspaceMeta {
                name: "Vec Test".to_owned(),
                icon: None,
                description: String::new(),
                avatar_blob_hash: None,
            },
            settings: WorkspaceSettings::default(),
            custom_properties: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    fn make_doc(ws_id: &str, id: &str, title: &str, paragraphs: &[(&str, &str)]) -> Doc {
        let now = Utc::now();
        let mut root_block_ids = Vec::new();
        let mut blocks = BTreeMap::new();
        for &(bid, text) in paragraphs {
            root_block_ids.push(bid.to_owned());
            blocks.insert(
                bid.to_owned(),
                Block {
                    id: bid.to_owned(),
                    parent_id: None,
                    kind: BlockKind::Paragraph,
                    content: vec![RichTextSpan::plain(text)],
                    children: Vec::new(),
                    created_at: now,
                    updated_at: now,
                },
            );
        }
        Doc {
            id: id.to_owned(),
            workspace_id: ws_id.to_owned(),
            meta: DocMeta {
                title: title.to_owned(),
                icon: None,
                cover_blob_hash: None,
                primary_mode: DocMode::Page,
                paper_stock: None,
                full_width: None,
                tags: Vec::new(),
                folder_id: None,
                favorite: false,
                is_template: false,
                is_journal: false,
                journal_date: None,
                trashed: false,
                trashed_at: None,
                properties: BTreeMap::new(),
                created_at: now,
                updated_at: now,
            },
            root_block_ids,
            blocks,
            elements: BTreeMap::new(),
            viewport: Viewport::default(),
            comments: Vec::new(),
            revision: 1,
        }
    }

    #[test]
    fn embeddings_are_deterministic_l2_normalized_and_quantize_accurately() {
        let a = embed_text_local("Local-first CRDT syncing with Lamport timestamps");
        let b = embed_text_local("Local-first CRDT syncing with Lamport timestamps");
        let c = embed_text_local("Offline CRDT merge using Lamport clocks");
        let d = embed_text_local("Strawberry shortcake baking temperature oven");
        assert_eq!(a, b);
        let norm: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-4, "expected unit norm, got {norm}");

        let (qa, sa) = quantize_mrl_int8(&a);
        let (qc, sc) = quantize_mrl_int8(&c);
        let (qd, sd) = quantize_mrl_int8(&d);
        assert_eq!(qa.len(), EMBED_DIMS);

        let sim_self = cosine_int8(&qa, sa, &qa, sa);
        let sim_rel = cosine_int8(&qa, sa, &qc, sc);
        let sim_unrel = cosine_int8(&qa, sa, &qd, sd);
        assert!(sim_self > 0.99);
        assert!(
            sim_rel > sim_unrel + 0.2,
            "related ({sim_rel}) should beat unrelated ({sim_unrel})"
        );
    }

    #[test]
    fn hybrid_search_fuses_fts_vectors_and_link_graph_boost_and_rejects_irrelevant() {
        let storage = Storage::open_in_memory().expect("open");
        init(storage.conn()).expect("fts init");
        storage.upsert_workspace(&make_ws("ws-1")).expect("ws");

        let mut doc_a = make_doc(
            "ws-1",
            "doc-a",
            "CRDT Engine Spec",
            &[("b-a1", "Offline Lamport CRDT synchronization merges edits locally.")],
        );
        doc_a.blocks.get_mut("b-a1").unwrap().content.push(RichTextSpan {
            text: "@Linked Neighbor".to_owned(),
            marks: TextMarks {
                doc_ref: Some("doc-b".to_owned()),
                ..TextMarks::default()
            },
        });
        let doc_b = make_doc(
            "ws-1",
            "doc-b",
            "Linked Neighbor",
            &[("b-b1", "Storage durability details and replica merge verification.")],
        );
        let doc_c = make_doc(
            "ws-1",
            "doc-c",
            "Unlinked Other",
            &[("b-c1", "Storage durability details and replica merge verification.")],
        );

        for d in [&doc_a, &doc_b, &doc_c] {
            storage.save_doc(d).expect("save");
            reindex_doc(storage.conn(), &DocBundle::from_doc(d.clone())).expect("fts");
        }
        let (docs_n, chunks_n) =
            reindex_workspace_vectors(storage.conn(), "ws-1").expect("vec reindex");
        assert_eq!(docs_n, 3);
        assert!(chunks_n >= 6);

        let hits = hybrid_search(
            storage.conn(),
            "ws-1",
            "CRDT replica merge",
            None,
            5,
            true,
        )
        .expect("hybrid");
        assert!(!hits.is_empty());
        assert_eq!(hits[0].doc_id, "doc-a");
        // Linked neighbor (doc-b) receives 1-hop graph boost over identical unlinked doc-c.
        let b_hit = hits.iter().find(|h| h.doc_id == "doc-b");
        let c_hit = hits.iter().find(|h| h.doc_id == "doc-c");
        if let (Some(bh), Some(ch)) = (b_hit, c_hit) {
            assert!(bh.graph_boost.unwrap_or(0.0) > 0.0);
            assert!(ch.graph_boost.is_none());
            assert!(bh.rerank_score > ch.rerank_score);
        } else {
            assert!(b_hit.is_some(), "expected linked doc-b in hits: {hits:?}");
        }

        // Scoped search restricts strictly to scope_doc_id.
        let scoped = hybrid_search(
            storage.conn(),
            "ws-1",
            "storage durability",
            Some("doc-c"),
            5,
            false,
        )
        .expect("scoped");
        assert!(!scoped.is_empty());
        assert!(scoped.iter().all(|h| h.doc_id == "doc-c"));

        // Completely irrelevant query returns empty so RAG reports grounded: false.
        let none = hybrid_search(
            storage.conn(),
            "ws-1",
            "quantum unicorn banana pancake recipe",
            None,
            5,
            true,
        )
        .expect("irrelevant");
        assert!(none.is_empty(), "expected no hits, got {none:?}");
    }
}
