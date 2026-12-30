//! Grounded NotebookLM-style answer synthesizer with inline `[1]`, `[2]` source citations.

use std::time::Instant;

use la_model::{
    AiConfig, DetectedProvider, HybridHit, RagAnswer, RagCitation, new_id,
};

use crate::providers::{
    BUILTIN_MODEL_NAME, BUILTIN_PROVIDER_ID, chat_completion_openai_compat,
    resolve_active_provider, run_async,
};

/// Output returned by [`synthesize_rag_answer`] before persistence/telemetry wrapping.
#[derive(Debug, Clone)]
pub struct RagSynthesisOutput {
    pub answer: RagAnswer,
}

/// Synthesize a strictly grounded answer from retrieved [`HybridHit`] chunks.
///
/// - When `hits` is empty, returns `grounded: false` and an honest `"Not found in your workspace"`
///   response with zero citations.
/// - When an OpenAI-compatible local provider is configured/discovered and reachable, calls
///   `/v1/chat/completions` with a strict citation-only system prompt and gracefully falls back
///   to the deterministic extractive offline synthesizer on any error.
pub async fn synthesize_rag_answer(
    query: &str,
    hits: Vec<HybridHit>,
    config: &AiConfig,
    providers: &[DetectedProvider],
    feedback_hints: &[String],
) -> RagAnswer {
    let started = Instant::now();
    let interaction_id = new_id();

    if hits.is_empty() {
        return RagAnswer {
            interaction_id,
            answer_markdown: "Not found in your workspace.\n\nNo matching documents, blocks, databases, or canvas elements were found for that question. Try rephrasing your query, widening the scope to the full workspace, or running **Reindex Embeddings**."
                .to_owned(),
            citations: Vec::new(),
            retrieval_hits: Vec::new(),
            provider_used: BUILTIN_PROVIDER_ID.to_owned(),
            model_used: BUILTIN_MODEL_NAME.to_owned(),
            latency_ms: started.elapsed().as_millis() as u64,
            grounded: false,
        };
    }

    let citations: Vec<RagCitation> = hits
        .iter()
        .enumerate()
        .map(|(idx, hit)| RagCitation {
            index: idx + 1,
            doc_id: hit.doc_id.clone(),
            doc_title: hit.doc_title.clone(),
            block_id: hit.block_id.clone(),
            snippet: hit.snippet.clone(),
            score: hit.rerank_score,
            source_kind: hit.source_kind.clone(),
        })
        .collect();

    if let Some((provider_id, endpoint, model)) = resolve_active_provider(config, providers) {
        let system_prompt = build_rag_system_prompt(feedback_hints, config.enable_feedback_memory);
        let user_prompt = build_rag_user_prompt(query, &citations);
        if let Ok(raw) = chat_completion_openai_compat(
            &endpoint,
            &model,
            &system_prompt,
            &user_prompt,
            config.temperature,
        )
        .await
        {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return RagAnswer {
                    interaction_id,
                    answer_markdown: trimmed.to_owned(),
                    citations,
                    retrieval_hits: hits,
                    provider_used: provider_id,
                    model_used: model,
                    latency_ms: started.elapsed().as_millis() as u64,
                    grounded: true,
                };
            }
        }
    }

    let answer_markdown = synthesize_extractive_markdown(
        query,
        &citations,
        if config.enable_feedback_memory {
            feedback_hints
        } else {
            &[]
        },
    );

    RagAnswer {
        interaction_id,
        answer_markdown,
        citations,
        retrieval_hits: hits,
        provider_used: BUILTIN_PROVIDER_ID.to_owned(),
        model_used: BUILTIN_MODEL_NAME.to_owned(),
        latency_ms: started.elapsed().as_millis() as u64,
        grounded: true,
    }
}

/// Synchronous wrapper around [`synthesize_rag_answer`].
#[must_use]
pub fn synthesize_rag_answer_sync(
    query: String,
    hits: Vec<HybridHit>,
    config: AiConfig,
    providers: Vec<DetectedProvider>,
    feedback_hints: Vec<String>,
) -> RagAnswer {
    run_async(async move {
        synthesize_rag_answer(&query, hits, &config, &providers, &feedback_hints).await
    })
}

fn build_rag_system_prompt(feedback_hints: &[String], use_feedback: bool) -> String {
    let mut prompt = String::from(
        "You are Looseleaf's local-first research assistant. Answer ONLY using the provided numbered workspace excerpts. \
Cite every factual claim inline with [1], [2], etc. Never fabricate facts outside the excerpts. \
If the excerpts do not answer the question, reply: 'Not found in your workspace.'",
    );
    if use_feedback && !feedback_hints.is_empty() {
        prompt.push_str("\n\nUser feedback preferences from prior answers:\n");
        for hint in feedback_hints.iter().take(4) {
            prompt.push_str("- ");
            prompt.push_str(hint);
            prompt.push('\n');
        }
    }
    prompt
}

fn build_rag_user_prompt(query: &str, citations: &[RagCitation]) -> String {
    let mut out = format!("Question: {query}\n\nSources:\n");
    for c in citations {
        out.push_str(&format!(
            "[{}] {} ({}): {}\n",
            c.index, c.doc_title, c.source_kind, c.snippet
        ));
    }
    out
}

fn synthesize_extractive_markdown(
    query: &str,
    citations: &[RagCitation],
    feedback_hints: &[String],
) -> String {
    let mut unique_titles: Vec<&str> = Vec::new();
    for c in citations {
        if !unique_titles.contains(&c.doc_title.as_str()) {
            unique_titles.push(c.doc_title.as_str());
        }
    }

    let source_summary = match unique_titles.len() {
        0 => "your workspace".to_owned(),
        1 => format!("**{}**", unique_titles[0]),
        2 => format!("**{}** and **{}**", unique_titles[0], unique_titles[1]),
        n => format!(
            "**{}**, **{}**, and {} other note(s)",
            unique_titles[0],
            unique_titles[1],
            n - 2
        ),
    };

    let concise_mode = feedback_hints.iter().any(|h| {
        let lower = h.to_lowercase();
        lower.contains("short") || lower.contains("concise") || lower.contains("brief")
    });
    let max_bullets = if concise_mode { 3 } else { 5 }.min(citations.len());

    let mut md = format!(
        "Based on {source_summary}, here is what your workspace says about *\"{query}\"*:\n"
    );
    for c in citations.iter().take(max_bullets) {
        let excerpt = first_sentences(&c.snippet, if concise_mode { 1 } else { 2 });
        md.push_str(&format!(
            "\n- {excerpt} [{}] (*{}*)",
            c.index, c.doc_title
        ));
    }

    if !feedback_hints.is_empty() {
        md.push_str(&format!(
            "\n\n*Adapted from {} feedback note(s).*",
            feedback_hints.len()
        ));
    }

    md
}

fn first_sentences(text: &str, count: usize) -> String {
    let clean = text.trim();
    if clean.is_empty() || count == 0 {
        return String::new();
    }
    let mut end = clean.len();
    let mut seen = 0usize;
    let chars: Vec<(usize, char)> = clean.char_indices().collect();
    for i in 0..chars.len() {
        let (idx, ch) = chars[i];
        if (ch == '.' || ch == '!' || ch == '?')
            && (i + 1 == chars.len() || chars[i + 1].1.is_whitespace())
        {
            seen += 1;
            if seen >= count {
                end = idx + ch.len_utf8();
                break;
            }
        }
    }
    clean[..end].trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::builtin_provider;

    #[test]
    fn rag_returns_ungrounded_honestly_when_no_hits() {
        let ans = synthesize_rag_answer_sync(
            "quantum unicorns".to_owned(),
            Vec::new(),
            AiConfig::default(),
            vec![builtin_provider()],
            Vec::new(),
        );
        assert!(!ans.grounded);
        assert!(ans.citations.is_empty());
        assert!(ans.answer_markdown.contains("Not found in your workspace"));
    }

    #[test]
    fn rag_synthesizes_grounded_extractive_answer_with_citations() {
        let hits = vec![
            HybridHit {
                chunk_id: "d1:blk:b1".to_owned(),
                doc_id: "d1".to_owned(),
                doc_title: "Architecture".to_owned(),
                block_id: Some("b1".to_owned()),
                source_kind: "block".to_owned(),
                snippet: "Looseleaf uses Lamport CRDT operation logs for offline edits. Every edit persists locally in SQLite.".to_owned(),
                fts_rank: Some(1),
                vec_score: Some(0.88),
                graph_boost: None,
                rrf_score: 0.032,
                rerank_score: 0.94,
            },
            HybridHit {
                chunk_id: "d2:blk:b2".to_owned(),
                doc_id: "d2".to_owned(),
                doc_title: "Sync Notes".to_owned(),
                block_id: Some("b2".to_owned()),
                source_kind: "block".to_owned(),
                snippet: "Undo stacks restore both document blocks and attached inline databases.".to_owned(),
                fts_rank: Some(2),
                vec_score: Some(0.61),
                graph_boost: Some(0.08),
                rrf_score: 0.030,
                rerank_score: 0.78,
            },
        ];

        let ans = synthesize_rag_answer_sync(
            "How does offline sync work?".to_owned(),
            hits,
            AiConfig::default(),
            vec![builtin_provider()],
            vec!["Keep answers concise".to_owned()],
        );
        assert!(ans.grounded);
        assert_eq!(ans.citations.len(), 2);
        assert!(ans.answer_markdown.contains("[1]"));
        assert!(ans.answer_markdown.contains("[2]"));
        assert!(ans.answer_markdown.contains("Architecture"));
        assert_eq!(ans.provider_used, BUILTIN_PROVIDER_ID);
    }
}
