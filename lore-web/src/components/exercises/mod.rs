//! Phase 2 exercise widgets (LORE-BUILD.md §8, plan §5.3).
//!
//! One Leptos component per `lore_core::Exercise` variant. Each widget renders
//! its interactive UI and updates `answer: RwSignal<Option<Answer>>` — setting
//! `Some(..)` only when the learner has provided a complete, checkable answer.
//!
//! Shuffling (`TapToBuild`, `MatchPairs`, `ReorderLines`) is deterministic from
//! the exercise id so Playwright tests and reloads never flake.

use leptos::prelude::*;
use lore_core::{Answer, Choice, Exercise};

use crate::components::Icon;

/// Deterministic Fisher-Yates permutation seeded by `seed` (FNV-1a 64-bit).
/// Guarantees `order != [0, 1, ..., len-1]` when `len >= 2` so word banks and
/// Parsons exercises always start scrambled.
pub fn deterministic_order(seed: &str, len: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    if len < 2 {
        return order;
    }

    let mut state: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes() {
        state ^= b as u64;
        state = state.wrapping_mul(0x0100_0000_01b3);
    }

    for i in (1..len).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state as usize) % (i + 1);
        order.swap(i, j);
    }

    if order.iter().enumerate().all(|(i, &v)| i == v) {
        order.rotate_left(1);
    }
    order
}

/// Dispatch an `Exercise` to its matching interactive widget.
#[component]
pub fn ExerciseView(
    exercise: Exercise,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
    on_typing: Callback<bool>,
    #[prop(default = false)] is_japanese: bool,
) -> impl IntoView {
    match exercise {
        Exercise::MultipleChoice { id, options, .. } => view! {
            <MultipleChoiceWidget id=id options=options answer=answer disabled=disabled />
        }
        .into_any(),
        Exercise::TapToBuild { id, tiles, .. } => view! {
            <TapToBuildWidget id=id tiles=tiles answer=answer disabled=disabled />
        }
        .into_any(),
        Exercise::MatchPairs {
            id, left, right, ..
        } => view! {
            <MatchPairsWidget id=id left=left right=right answer=answer disabled=disabled />
        }
        .into_any(),
        Exercise::FillBlank {
            id, before, after, ..
        } => view! {
            <FillBlankWidget
                id=id
                before=before
                after=after
                answer=answer
                disabled=disabled
                on_typing=on_typing
                is_japanese=is_japanese
            />
        }
        .into_any(),
        Exercise::TypeAnswer { id, .. } => view! {
            <TypeAnswerWidget
                id=id
                answer=answer
                disabled=disabled
                on_typing=on_typing
                is_japanese=is_japanese
            />
        }
        .into_any(),
        Exercise::ReorderLines { id, lines, .. } => view! {
            <ReorderLinesWidget id=id lines=lines answer=answer disabled=disabled />
        }
        .into_any(),
    }
}

/// Render phrase text with its phonetic pronunciation reading underneath
/// whenever an explicit `pronunciation` is present OR `lore_core::pronunciation_for`
/// resolves a built-in reading (Japanese romaji). Shows pronunciation, NOT translation.
#[component]
fn PhraseText(
    text: String,
    #[prop(default = None)] pronunciation: Option<String>,
) -> impl IntoView {
    let reading = lore_core::pronunciation_for(pronunciation.as_deref(), &text);
    view! {
        <span class="phrase-stack">
            <span class="phrase-main">{text}</span>
            {reading.map(|r| view! {
                <span class="phrase-reading" data-testid="phrase-reading">{r}</span>
            })}
        </span>
    }
}

/// 1. Multiple choice — tappable vertical list of options.
#[component]
fn MultipleChoiceWidget(
    id: String,
    options: Vec<Choice>,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
) -> impl IntoView {
    let selected = RwSignal::new(None::<usize>);

    view! {
        <div class="mc-list" role="radiogroup" aria-label="Choose an answer" data-exercise-id=id>
            {options
                .into_iter()
                .enumerate()
                .map(|(idx, choice)| {
                    let is_selected = move || selected.get() == Some(idx);
                    view! {
                        <button
                            type="button"
                            class=move || {
                                if is_selected() {
                                    "mc-option mc-option-selected"
                                } else {
                                    "mc-option"
                                }
                            }
                            role="radio"
                            aria-checked=move || is_selected().to_string()
                            data-option-index=idx.to_string()
                            disabled=disabled
                            on:click=move |_| {
                                if !disabled {
                                    selected.set(Some(idx));
                                    answer.set(Some(Answer::Choice(idx)));
                                }
                            }
                        >
                            <PhraseText text=choice.text pronunciation=choice.pronunciation />
                            {move || {
                                if is_selected() {
                                    view! { <Icon icon=icondata::LuCheck /> }.into_any()
                                } else {
                                    view! { <span></span> }.into_any()
                                }
                            }}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// 2. Tap-to-build (word bank) — tap bank tiles to append, tap placed tiles to remove.
#[component]
fn TapToBuildWidget(
    id: String,
    tiles: Vec<String>,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
) -> impl IntoView {
    let bank_order = deterministic_order(&id, tiles.len());
    let total = tiles.len();
    let placed = RwSignal::new(Vec::<usize>::new());
    let tiles_stored = StoredValue::new(tiles);

    let sync_answer = move |seq: &[usize]| {
        if seq.len() == total {
            answer.set(Some(Answer::Sequence(seq.to_vec())));
        } else {
            answer.set(None);
        }
    };

    view! {
        <div class="lesson-exercise-area" data-exercise-id=id>
            <div class="wb-answer" aria-label="Your answer" data-testid="wb-answer">
                {move || {
                    let seq = placed.get();
                    if seq.is_empty() {
                        view! {
                            <span class="wb-placeholder">"Tap words below to build the phrase"</span>
                        }
                        .into_any()
                    } else {
                        seq.into_iter()
                            .enumerate()
                            .map(|(pos, tile_idx)| {
                                let label = tiles_stored
                                    .with_value(|ts| ts.get(tile_idx).cloned().unwrap_or_default());
                                view! {
                                    <button
                                        type="button"
                                        class="wb-tile wb-tile-placed"
                                        data-tile-index=tile_idx.to_string()
                                        disabled=disabled
                                        on:click=move |_| {
                                            if !disabled {
                                                placed.update(|list| {
                                                    if pos < list.len() {
                                                        list.remove(pos);
                                                    }
                                                });
                                                sync_answer(&placed.get_untracked());
                                            }
                                        }
                                    >
                                        <PhraseText text=label />
                                    </button>
                                }
                            })
                            .collect_view()
                            .into_any()
                    }
                }}
            </div>

            <div class="wb-bank" aria-label="Word bank" data-testid="wb-bank">
                {bank_order
                    .into_iter()
                    .map(|tile_idx| {
                        let label = tiles_stored
                            .with_value(|ts| ts.get(tile_idx).cloned().unwrap_or_default());
                        view! {
                            {move || {
                                let is_placed = placed.get().contains(&tile_idx);
                                if is_placed {
                                    view! {
                                        <span class="wb-slot" aria-hidden="true">{label.clone()}</span>
                                    }
                                    .into_any()
                                } else {
                                    let text = label.clone();
                                    view! {
                                        <button
                                            type="button"
                                            class="wb-tile"
                                            data-tile-index=tile_idx.to_string()
                                            disabled=disabled
                                            on:click=move |_| {
                                                if !disabled {
                                                    placed.update(|list| {
                                                        if !list.contains(&tile_idx) {
                                                            list.push(tile_idx);
                                                        }
                                                    });
                                                    sync_answer(&placed.get_untracked());
                                                }
                                            }
                                        >
                                            <PhraseText text=text />
                                        </button>
                                    }
                                    .into_any()
                                }
                            }}
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

/// 3. Match pairs — tap one item from each column to form a pair.
/// Tapping an already-paired item removes its pair so the learner can adjust.
#[component]
fn MatchPairsWidget(
    id: String,
    left: Vec<String>,
    right: Vec<String>,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
) -> impl IntoView {
    let total = left.len();
    let right_order = deterministic_order(&format!("{id}:right"), right.len());
    let sel_left = RwSignal::new(None::<usize>);
    let sel_right = RwSignal::new(None::<usize>);
    let pairs = RwSignal::new(Vec::<(usize, usize)>::new());

    let sync_answer = move |ps: &[(usize, usize)]| {
        if ps.len() == total {
            answer.set(Some(Answer::Pairs(ps.to_vec())));
        } else {
            answer.set(None);
        }
    };

    let try_pair = move || {
        if let (Some(l), Some(r)) = (sel_left.get_untracked(), sel_right.get_untracked()) {
            pairs.update(|list| {
                list.retain(|&(pl, pr)| pl != l && pr != r);
                list.push((l, r));
            });
            sel_left.set(None);
            sel_right.set(None);
            sync_answer(&pairs.get_untracked());
        }
    };

    view! {
        <div class="lesson-exercise-area" data-exercise-id=id>
            <div class="mp-grid">
                <div class="mp-col" aria-label="Left column">
                    {left
                        .into_iter()
                        .enumerate()
                        .map(|(l_idx, text)| {
                            view! {
                                <button
                                    type="button"
                                    class=move || {
                                        if sel_left.get() == Some(l_idx) {
                                            "mp-item mp-item-selected"
                                        } else if pairs.get().iter().any(|&(pl, _)| pl == l_idx) {
                                            "mp-item mp-item-paired"
                                        } else {
                                            "mp-item"
                                        }
                                    }
                                    data-left-index=l_idx.to_string()
                                    disabled=disabled
                                    on:click=move |_| {
                                        if disabled {
                                            return;
                                        }
                                        if pairs.get_untracked().iter().any(|&(pl, _)| pl == l_idx) {
                                            pairs.update(|list| list.retain(|&(pl, _)| pl != l_idx));
                                            sync_answer(&pairs.get_untracked());
                                            return;
                                        }
                                        if sel_left.get_untracked() == Some(l_idx) {
                                            sel_left.set(None);
                                        } else {
                                            sel_left.set(Some(l_idx));
                                            try_pair();
                                        }
                                    }
                                >
                                    <PhraseText text=text />
                                </button>
                            }
                        })
                        .collect_view()}
                </div>

                <div class="mp-col" aria-label="Right column">
                    {right_order
                        .into_iter()
                        .map(|r_idx| {
                            let text = right.get(r_idx).cloned().unwrap_or_default();
                            view! {
                                <button
                                    type="button"
                                    class=move || {
                                        if sel_right.get() == Some(r_idx) {
                                            "mp-item mp-item-selected"
                                        } else if pairs.get().iter().any(|&(_, pr)| pr == r_idx) {
                                            "mp-item mp-item-paired"
                                        } else {
                                            "mp-item"
                                        }
                                    }
                                    data-right-index=r_idx.to_string()
                                    disabled=disabled
                                    on:click=move |_| {
                                        if disabled {
                                            return;
                                        }
                                        if pairs.get_untracked().iter().any(|&(_, pr)| pr == r_idx) {
                                            pairs.update(|list| list.retain(|&(_, pr)| pr != r_idx));
                                            sync_answer(&pairs.get_untracked());
                                            return;
                                        }
                                        if sel_right.get_untracked() == Some(r_idx) {
                                            sel_right.set(None);
                                        } else {
                                            sel_right.set(Some(r_idx));
                                            try_pair();
                                        }
                                    }
                                >
                                    <PhraseText text=text />
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
            <p class="mp-hint">
                {move || {
                    let count = pairs.get().len();
                    format!("{count} of {total} paired — tap a green card to undo")
                }}
            </p>
        </div>
    }
}

/// 4. Fill the blank — explicit `before` + inline input + `after`.
#[component]
fn FillBlankWidget(
    id: String,
    before: String,
    after: String,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
    on_typing: Callback<bool>,
    #[prop(default = false)] is_japanese: bool,
) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let hint = if is_japanese {
        "Romaji or Japanese kana both accepted."
    } else {
        "Spacing and capitalisation are normalised automatically."
    };

    view! {
        <div class="lesson-exercise-area" data-exercise-id=id>
            <div class="fb-sentence">
                {(!before.is_empty()).then(|| view! { <PhraseText text=before /> })}
                <input
                    type="text"
                    class="fb-input"
                    aria-label="Fill in the blank"
                    placeholder="Type answer"
                    prop:value=move || text.get()
                    disabled=disabled
                    on:focus=move |_| on_typing.run(true)
                    on:blur=move |_| on_typing.run(false)
                    on:input=move |ev| {
                        let val = event_target_value(&ev);
                        let valid = !val.trim().is_empty();
                        text.set(val.clone());
                        answer.set(if valid { Some(Answer::Text(val)) } else { None });
                    }
                />
                {(!after.is_empty()).then(|| view! { <PhraseText text=after /> })}
            </div>
            <p class="ta-hint">{hint}</p>
        </div>
    }
}

/// 5. Type answer — free-text input.
#[component]
fn TypeAnswerWidget(
    id: String,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
    on_typing: Callback<bool>,
    #[prop(default = false)] is_japanese: bool,
) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let placeholder = if is_japanese {
        "Type in Japanese or romaji"
    } else {
        "Type your answer"
    };
    let hint = if is_japanese {
        "Romaji or Japanese kana both accepted."
    } else {
        "Spacing and capitalisation are normalised automatically."
    };

    view! {
        <div class="ta-wrap" data-exercise-id=id>
            <input
                type="text"
                class="ta-input"
                aria-label="Type your answer"
                placeholder=placeholder
                prop:value=move || text.get()
                disabled=disabled
                on:focus=move |_| on_typing.run(true)
                on:blur=move |_| on_typing.run(false)
                on:input=move |ev| {
                    let val = event_target_value(&ev);
                    let valid = !val.trim().is_empty();
                    text.set(val.clone());
                    answer.set(if valid { Some(Answer::Text(val)) } else { None });
                }
            />
            <p class="ta-hint">{hint}</p>
        </div>
    }
}

/// 6. Reorder lines (Parsons) — accessible up/down buttons so reordering works
/// cleanly on touchscreens and keyboards without fragile drag-and-drop.
#[component]
fn ReorderLinesWidget(
    id: String,
    lines: Vec<String>,
    answer: RwSignal<Option<Answer>>,
    disabled: bool,
) -> impl IntoView {
    let initial = deterministic_order(&id, lines.len());
    // Reorder lines is always a valid permutation, so CHECK is immediately enabled.
    answer.set(Some(Answer::Sequence(initial.clone())));

    let order = RwSignal::new(initial);
    let lines_stored = StoredValue::new(lines);

    let swap = move |a: usize, b: usize| {
        if disabled {
            return;
        }
        order.update(|list| {
            if a < list.len() && b < list.len() {
                list.swap(a, b);
            }
        });
        answer.set(Some(Answer::Sequence(order.get_untracked())));
    };

    view! {
        <div class="rl-list" aria-label="Reorder lines" data-exercise-id=id>
            {move || {
                let current = order.get();
                let len = current.len();
                current
                    .into_iter()
                    .enumerate()
                    .map(|(pos, line_idx)| {
                        let text = lines_stored
                            .with_value(|ls| ls.get(line_idx).cloned().unwrap_or_default());
                        let cant_move_up = disabled || pos == 0;
                        let cant_move_down = disabled || pos + 1 >= len;
                        view! {
                            <div class="rl-row" data-line-index=line_idx.to_string()>
                                <span class="rl-index">{pos + 1}</span>
                                <span class="rl-text"><PhraseText text=text /></span>
                                <div class="rl-controls">
                                    <button
                                        type="button"
                                        class="rl-move-btn"
                                        aria-label="Move up"
                                        disabled=cant_move_up
                                        on:click=move |_| {
                                            if pos > 0 {
                                                swap(pos, pos - 1);
                                            }
                                        }
                                    >
                                        <Icon icon=icondata::LuArrowUp />
                                    </button>
                                    <button
                                        type="button"
                                        class="rl-move-btn"
                                        aria-label="Move down"
                                        disabled=cant_move_down
                                        on:click=move |_| {
                                            if pos + 1 < len {
                                                swap(pos, pos + 1);
                                            }
                                        }
                                    >
                                        <Icon icon=icondata::LuArrowDown />
                                    </button>
                                </div>
                            </div>
                        }
                    })
                    .collect_view()
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_order_is_stable_and_scrambled() {
        let a = deterministic_order("1.2-ttb-1", 2);
        let b = deterministic_order("1.2-ttb-1", 2);
        assert_eq!(a, b);
        assert_eq!(a, vec![1, 0]);
    }

    #[test]
    fn deterministic_order_is_permutation() {
        let order = deterministic_order("2.3-mp-1:right", 4);
        assert_eq!(order.len(), 4);
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3]);
        assert_ne!(order, vec![0, 1, 2, 3]);
    }
}
