//! Check textual overlap in retrieved snippets. This does not establish truth
//! or editorial independence. Do not display it as a fact-check of a whole lesson.
use lore_core::Evidence;
use serde_json::Value;

/// Keep words in order, preserving quantities and programming-language symbols.
fn terms(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(['.', ',', ';', ':', '"', '(', ')', '!', '?'])
                .to_lowercase()
        })
        .filter(|w| !matches!(w.as_str(), "" | "a" | "an" | "the"))
        .collect()
}

// Conservative domain grouping. Also group common country-code second levels.
fn publisher(url: &reqwest::Url) -> Option<String> {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = url.domain()?.trim_end_matches('.');
    let mut labels = host.rsplit('.');
    let tld = labels.next()?;
    let mut name = labels.next()?;
    if tld.len() == 2
        && matches!(
            name,
            "co" | "com" | "org" | "gov" | "go" | "net" | "edu" | "ac" | "or"
        )
    {
        name = labels.next()?;
    }
    if name.is_empty() || matches!(tld, "local" | "internal" | "localhost") {
        return None;
    }
    // Sharing a brand name across country domains is not a second publisher.
    Some(name.to_string())
}

fn supports(claim: &[String], text: &str) -> bool {
    let words = terms(text);
    // Conservative by design. A bag-of-words test accepts inverted relations,
    // missing negations and changes to a number or unit.
    !text.contains('?')
        && words.windows(claim.len()).any(|w| w == claim)
        && !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "not"
                    | "never"
                    | "no"
                    | "false"
                    | "myth"
                    | "incorrect"
                    | "untrue"
                    | "misconception"
                    | "may"
                    | "might"
                    | "possibly"
                    | "allegedly"
            ) || w.ends_with("n't")
                || w.ends_with("n’t")
        })
}

/// The model proposes text only. Source addresses always come from retrieval.
/// Expected object: {"claim": "...", "quotes": ["...", "..."]}.
pub(crate) fn corroborate(facts: &[String], value: &Value) -> Option<Evidence> {
    let claim = value["claim"].as_str()?.trim();
    if claim.chars().count() > 200 || claim.contains('?') {
        return None;
    }
    let keys = terms(claim);
    if keys.len() < 3 {
        return None;
    }
    let [a, b] = value["quotes"].as_array()?.as_slice() else {
        return None;
    };
    let quotes = [a.as_str()?.trim(), b.as_str()?.trim()];
    if !quotes
        .iter()
        .all(|q| (24..=260).contains(&q.chars().count()) && supports(&keys, q))
        || terms(quotes[0]) == terms(quotes[1])
    {
        return None;
    }
    let mut sources = Vec::new();
    let mut domains = Vec::new();
    for quote in quotes {
        let (url, domain) = facts.iter().find_map(|line| {
            let (snippet, raw) = line.strip_suffix(')')?.rsplit_once(" (")?;
            let (_, body) = snippet.split_once(": ")?;
            // Guard against clipping qualifications and reproducing one
            // syndicated snippet with two slightly different selections.
            if !body.contains(quote)
                || !supports(&keys, body)
                || quotes.iter().all(|q| body.contains(q))
            {
                return None;
            }
            let url = reqwest::Url::parse(raw).ok()?;
            let domain = publisher(&url)?;
            (!domains.contains(&domain)).then_some((url, domain))
        })?;
        domains.push(domain);
        sources.push((url.to_string(), quote.to_owned()));
    }
    Some(Evidence {
        claim: claim.into(),
        sources,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "The Eiffel Tower opened in 1889 in Paris.";
    const B: &str = "In France, the Eiffel Tower opened in 1889.";
    fn check(other: &str, host: &str, claim: &str) -> Option<Evidence> {
        let facts = [
            format!("History: {A} (https://a.example.co.uk/paris)"),
            format!("Paris: {other} ({host})"),
        ];
        corroborate(&facts, &json!({"claim":claim,"quotes":[A,other]}))
    }

    #[test]
    fn requires_two_sites_and_preserves_exact_sources() {
        let claim = "Eiffel Tower opened in 1889";
        let ev = check(B, "https://museum.fr/visit", claim).unwrap();
        assert_eq!(ev.sources[1], ("https://museum.fr/visit".into(), B.into()));
        for host in [
            "https://b.example.co.uk",
            "https://example.fr",
            "javascript:x",
            "https://user@other.org",
        ] {
            assert!(check(B, host, claim).is_none());
        }
        assert!(check(A, "https://mirror.org", claim).is_none());
    }

    #[test]
    fn rejects_topic_overlap_contradictions_and_invented_quotes() {
        let claim = "Eiffel Tower opened in 1889";
        for text in [
            "A museum opened near the Eiffel Tower in 1889.",
            "The Eiffel Tower opened in 1899 in France.",
            "It is false that the Eiffel Tower opened in 1889.",
        ] {
            assert!(check(text, "https://museum.fr", claim).is_none());
        }
        let docs = [
            format!("History: {A} (https://example.org)"),
            format!("{B}: Unrelated (https://museum.fr)"),
        ];
        assert!(corroborate(&docs, &json!({"claim":claim,"quotes":[A,B]})).is_none());
        assert!(corroborate(&docs, &Value::Null).is_none());
        let clipped = [
            docs[0].clone(),
            format!("Dates: False claim: {B} (https://museum.fr)"),
        ];
        assert!(corroborate(&clipped, &json!({"claim":claim,"quotes":[A,B]})).is_none());
    }
}
