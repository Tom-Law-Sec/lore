//! Component gallery (plan §4.5): renders every primitive so the tokens and
//! the press / disabled / focus states can be eyeballed at 390x844. This is the
//! Phase 1 Playwright baseline target; task 6 captures the full baseline
//! (gallery + all 8 Pip states).

use leptos::prelude::*;

use crate::components::{
    Badge, BadgeTone, Button, ButtonVariant, Card, Checkbox, Chip, Icon, Pip, PipState, PipTrigger,
    ProgressBar, TextInput, Tile, TileTone,
};

#[component]
pub fn Gallery() -> impl IntoView {
    // Interactive state for the controllable primitives.
    let chip_selected = RwSignal::new(true);
    let checkbox_value = RwSignal::new(false);
    let text_value = RwSignal::new(String::new());

    // Pip showcase (task 5): one Pip per state (ambient, looping) plus a
    // trigger demo. The showcase trigger is shared and never fired; the demo
    // has its own ambient state + trigger so correct/wrong/celebrate can play
    // once and return (plan §4.3).
    let pip_showcase_trigger = RwSignal::new(None::<PipTrigger>);
    let pip_showcase_states: Vec<RwSignal<PipState>> =
        PipState::ALL.iter().map(|s| RwSignal::new(*s)).collect();
    let pip_demo_state = RwSignal::new(PipState::Idle);
    let pip_demo_trigger = RwSignal::new(None::<PipTrigger>);

    view! {
        <div class="gallery">
            <h1>"Component gallery"</h1>
            <p class="gallery-note">
                "Phase 1 primitives — press, disabled and focus states; 44px targets."
            </p>

            <section class="gallery-section">
                <h2>"Button"</h2>
                <div class="gallery-row">
                    <Button variant=ButtonVariant::Amber>"Start"</Button>
                    <Button variant=ButtonVariant::Teal>"Continue"</Button>
                    <Button variant=ButtonVariant::Ghost>"Cancel"</Button>
                </div>
                <div class="gallery-row">
                    <Button variant=ButtonVariant::Amber icon=icondata::LuFlame>"Streak"</Button>
                    <Button variant=ButtonVariant::Teal disabled=true>"Disabled"</Button>
                    <Button variant=ButtonVariant::Ghost>"Focus me"</Button>
                </div>
            </section>

            <section class="gallery-section">
                <h2>"Card"</h2>
                <Card title="Unit 1 — Hiragana">
                    <p>"A card with a 16px radius, 2px border and a 4px bottom lip."</p>
                </Card>
            </section>

            <section class="gallery-section">
                <h2>"Chip"</h2>
                <div class="gallery-row">
                    <Chip
                        label="Japanese"
                        selected=chip_selected.read_only()
                        on_click=Callback::new(move |_| chip_selected.update(|v| *v = !*v))
                    />
                    <Chip label="Kanji"/>
                    <Chip label="Vocabulary"/>
                </div>
            </section>

            <section class="gallery-section">
                <h2>"Checkbox"</h2>
                <Checkbox label="Remember my progress" value=checkbox_value/>
                <Checkbox label="Disabled option" value=RwSignal::new(true) disabled=true/>
            </section>

            <section class="gallery-section">
                <h2>"TextInput"</h2>
                <TextInput
                    value=text_value
                    label="Your name"
                    placeholder="Type here"
                />
                <TextInput value=RwSignal::new(String::new()) label="Disabled" placeholder="—" disabled=true/>
            </section>

            <section class="gallery-section">
                <h2>"ProgressBar"</h2>
                <div class="gallery-stack">
                    <ProgressBar value=0.35 label="Unit progress"/>
                    <ProgressBar value=0.72 label="Lesson progress"/>
                </div>
            </section>

            <section class="gallery-section">
                <h2>"Badge"</h2>
                <div class="gallery-row">
                    <Badge label="Sourced" tone=BadgeTone::Teal/>
                    <Badge label="Executed" tone=BadgeTone::Green/>
                    <Badge label="Community" tone=BadgeTone::Neutral/>
                    <Badge label="FREE" tone=BadgeTone::Amber/>
                </div>
            </section>

            <section class="gallery-section">
                <h2>"Tile"</h2>
                <div class="gallery-row">
                    <Tile value="120" label="XP" tone=TileTone::Teal/>
                    <Tile value="92%" label="Accuracy" tone=TileTone::Amber/>
                    <Tile value="12m" label="Time" tone=TileTone::Green/>
                </div>
            </section>

            <section class="gallery-section">
                <h2>"Icon" (Lucide)</h2>
                <div class="gallery-row gallery-icons">
                    <Icon icon=icondata::LuFlame/>
                    <Icon icon=icondata::LuGem/>
                    <Icon icon=icondata::LuZap/>
                    <Icon icon=icondata::LuCheck/>
                    <Icon icon=icondata::LuStar/>
                    <Icon icon=icondata::LuLock/>
                    <Icon icon=icondata::LuTrophy/>
                    <Icon icon=icondata::LuHouse/>
                    <Icon icon=icondata::LuSignpost/>
                    <Icon icon=icondata::LuBookOpen/>
                    <Icon icon=icondata::LuVideo/>
                    <Icon icon=icondata::LuLayoutGrid/>
                    <Icon icon=icondata::LuX/>
                </div>
            </section>

            <section class="gallery-section">
                <h2>"Pip"</h2>
                <div class="gallery-pip-grid">
                    {pip_showcase_states
                        .iter()
                        .enumerate()
                        .map(|(i, sig)| {
                            let label = PipState::ALL[i].title();
                            view! {
                                <div class="gallery-pip-card">
                                    <Pip state=sig.read_only() trigger=pip_showcase_trigger/>
                                    <span class="gallery-pip-label">{label}</span>
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
                <div class="gallery-pip-demo">
                    <Pip state=pip_demo_state.read_only() trigger=pip_demo_trigger/>
                    <div class="gallery-row">
                        <Button
                            variant=ButtonVariant::Teal
                            on_click=Callback::new(move |_| {
                                pip_demo_trigger.set(Some(PipTrigger::Correct))
                            })
                        >
                            "Correct"
                        </Button>
                        <Button
                            variant=ButtonVariant::Amber
                            on_click=Callback::new(move |_| {
                                pip_demo_trigger.set(Some(PipTrigger::Wrong))
                            })
                        >
                            "Wrong"
                        </Button>
                        <Button
                            variant=ButtonVariant::Teal
                            on_click=Callback::new(move |_| {
                                pip_demo_trigger.set(Some(PipTrigger::Celebrate))
                            })
                        >
                            "Celebrate"
                        </Button>
                    </div>
                </div>
            </section>
        </div>
    }
}
