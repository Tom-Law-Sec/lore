//! Practice uses only learnt material, apart from individually attempted mistakes.
use crate::state::{checkpoint, use_course_catalog, use_game_state};
use leptos::prelude::*;
use lore_core::{Course, Exercise, GameState, Lesson, UnitStatus};

pub fn key(lesson: &str, index: usize) -> String {
    format!("{lesson}#{index}")
}
pub fn now() -> i64 {
    js_sys::Date::now() as i64
}

pub fn round(
    course: &Course,
    g: &GameState,
    mode: &str,
) -> Option<(Lesson, Vec<(String, String)>)> {
    let unit = mode
        .strip_prefix("unit-")
        .and_then(|n| n.parse::<usize>().ok());
    let limit = mode
        .strip_prefix("mix-")
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(10)
        .clamp(1, 20);
    let mut pool = vec![];
    for (number, u) in course.units.iter().enumerate() {
        if u.status != UnitStatus::Ready || unit.is_some_and(|n| n != number + 1) {
            continue;
        }
        for l in &u.lessons {
            for i in 0..l.exercises.len() {
                let id = key(&l.id, i);
                let last = g.exercise_reviews.get(&id);
                let missed = last.is_some_and(|v| !v.1);
                let eligible = if mode == "missed" {
                    missed
                } else {
                    g.completed_lessons.contains(&l.id)
                };
                if eligible {
                    pool.push((!missed, last.map_or(0, |v| v.0), i, l, id));
                }
            }
        }
    }
    pool.sort_by_key(|(ok, t, i, _, _)| (*ok, *t, *i));
    // Give each lesson a turn before repeating one. Outstanding errors still go first.
    if mode.starts_with("mix-") {
        let mut counts = std::collections::BTreeMap::new();
        let mut ranked = pool
            .into_iter()
            .map(|row| {
                let n = counts.entry((row.0, row.3.id.as_str())).or_insert(0usize);
                *n += 1;
                ((row.0, *n), row)
            })
            .collect::<Vec<_>>();
        ranked.sort_by_key(|r| r.0);
        pool = ranked.into_iter().map(|(_, row)| row).collect();
    }
    let mut run = pool.first()?.3.clone();
    run.teach_cards.clear();
    run.practical = None;
    run.exercises.clear();
    let mut source = vec![];
    for (_, _, i, l, id) in pool.into_iter().take(limit) {
        let mut ex = l.exercises[i].clone();
        if let Exercise::MultipleChoice {
            options, correct, ..
        } = &mut ex
            && options.len() > 1
        {
            let n = options.len();
            let shift = 1 + (now() as usize % (n - 1));
            options.rotate_left(shift);
            *correct = (*correct + n - shift) % n;
        }
        run.exercises.push(ex);
        source.push((id, l.title.clone()));
    }
    Some((run, source))
}

#[component]
pub fn SaveSection(id: String) -> impl IntoView {
    let gs = use_game_state();
    let id = StoredValue::new(id);
    let saved =
        move || gs.with(|g| id.with_value(|k| g.saved_sections.get(k).is_some_and(|v| v.1)));
    view! {
        <button type="button" class="save-section" data-testid="save-section" aria-pressed=move||saved().to_string()
            on:click=move |_|{let next=!saved(); gs.update(|g|{g.saved_sections.insert(id.get_value(),(now(),next));});}>
            {move||if saved(){"★  Saved in Study"}else{"☆  Save explanation"}}
        </button>
    }
}

#[component]
pub fn StudyTools() -> impl IntoView {
    let gs = use_game_state();
    let catalog = use_course_catalog();
    view! { {move||{
        let c=catalog.get().active_course();
        let g=gs.get();
        let mut saved=vec![];
        let mut next=None;
        let mut missed=0;
        let mut count=0;
        let mut done=0;
        let mut units=vec![];
        for (number,u) in c.units.iter().enumerate(){
            if u.status!=UnitStatus::Ready{continue;}
            let mut available=0;
            for l in &u.lessons{
                count+=1;
                if g.completed_lessons.contains(&l.id){done+=1;available+=l.exercises.len();}
                else if next.is_none(){next=Some(l);}
                for i in 0..l.exercises.len(){
                    if g.exercise_reviews.get(&key(&l.id,i)).is_some_and(|v|!v.1){missed+=1;}
                }
                for (i,card) in l.teach_cards.iter().enumerate(){
                    let id=key(&l.id,i);
                    if let Some(&(stamp,true))=g.saved_sections.get(&id){
                        saved.push((stamp,id,l.title.clone(),card.clone()));
                    }
                }
            }
            if available>0{units.push((number+1,u.title.clone(),available.min(10)));}
        }
        saved.sort_by_key(|v|std::cmp::Reverse(v.0));
        let progress=if count==0{0}else{100*done/count};
        let action=next.map(|l|{
            let (idx,_)=checkpoint(&l.id,l.exercises.len());
            let text=if idx==0{"Next lesson".to_string()}else if idx==l.exercises.len(){"Resume practical".into()}else{format!("Resume at question {}",idx+1)};
            view!{<a class="focus-link" href=format!("/lesson/{}",l.id)><small>{text}</small><strong>{l.title.clone()}" →"</strong></a>}
        });
        view!{
          <section class="study-focus" data-testid="study-focus">
            <div class="focus-top"><strong>{c.title.clone()}</strong><span>{format!("{done} / {count} ready lessons")}</span></div>
            <progress max="100" value=progress aria-label="Course progress"></progress>
            {action}
            {(missed>0).then(||view!{<a class="retry-link" data-testid="retry-missed" href="/practice/missed">{format!("Retry missed questions ({missed}) →")}</a>})}
            {(done>0).then(||view!{
              <details><summary>"Build a practice round"</summary>
                <p>"Missed questions come first, then the ones you haven’t seen in a while. Practice won’t change your lesson score."</p>
                <div class="mix-links">{[3,5,10].map(|n|view!{<a href=format!("/practice/mix-{n}")>{format!("Up to {n}")}</a>})}</div>
                {units.into_iter().map(|(i,title,n)|view!{<a class="unit-round" href=format!("/practice/unit-{i}")>{format!("{title} · {n} {} →",if n==1{"question"}else{"questions"})}</a>}).collect_view()}
              </details>
            })}
            <details data-testid="study-saves">
              <summary>{format!("Saved explanations ({})",saved.len())}</summary>
              {saved.is_empty().then(||view!{<p>"Tap ☆ Save explanation in a lesson to keep an example here."</p>})}
              {saved.into_iter().map(|(_,id,title,card)|view!{
                <details class="saved-note"><summary>{card.title}</summary>
                  <small>{title}</small>
                  <p>{card.explanation.clone()}</p>
                  <div class="voice-tools" data-text=card.explanation></div>
                  {card.example_code_or_phrase.map(|s|view!{<pre class="quiz-program">{s}</pre>})}
                  <SaveSection id=id/>
                </details>
              }).collect_view()}
            </details>
          </section>
        }
    }}}
}
