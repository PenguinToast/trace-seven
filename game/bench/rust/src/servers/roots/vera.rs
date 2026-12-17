//! Preserve the stolen agenda and pending triggers through Vera's optional
//! reveal. Only the accepted reveal yields choices naming cards in the grip.
use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Order {
    tag: Option<CardId>,
    power: bool,
    vera: bool,
}

impl Prompt {
    pub(crate) fn after_vera_tag(self, g: &mut Game) -> Result<(), &'static str> {
        let Step::VeraOrder(order) = self.step else {
            return Err("Missing Vera order after tag");
        };
        order.next(g, self)
    }
}

impl Order {
    pub(super) fn new(g: &mut Game, id: CardId) -> Self {
        Self {
            tag: matches!(
                card(id).id.as_str(),
                "oracle_thinktank" | "tomorrows_headline"
            )
            .then_some(id),
            power: crate::identity::top::power(g),
            vera: true,
        }
    }

    pub(super) fn pending(self) -> bool {
        self.vera || self.power || self.tag.is_some()
    }

    pub(super) fn options(self, g: &Game, prompt: Prompt, out: &mut Vec<Action>) {
        let order = Action {
            kind: "choice",
            trigger: Some("steal"),
            purpose: Some("order"),
            ..Action::default()
        };
        if let Some(id) = self.tag {
            out.push(Action {
                id: Some(id),
                runner_score: Some(g.scored[1].len() - 1),
                ..order
            });
        }
        if self.power {
            out.push(Action {
                id: Some(g.identities[0]),
                ..order
            });
        }
        if self.vera {
            out.push(Action {
                id: Some(prompt.id),
                site: prompt.site,
                ..order
            });
        }
    }

    pub(super) fn next(self, g: &mut Game, prompt: Prompt) -> Result<(), &'static str> {
        let count =
            usize::from(self.tag.is_some()) + usize::from(self.power) + usize::from(self.vera);
        if count > 1 {
            Prompt {
                step: Step::VeraOrder(self),
                ..prompt
            }
            .open(g);
            return Ok(());
        }
        if count == 1 {
            let mut choices = Vec::with_capacity(1);
            self.options(g, prompt, &mut choices);
            return self.resolve(g, prompt, choices[0]);
        }
        prompt.restore(g);
        g.side = Side::Runner;
        crate::run::next(g)
    }

    pub(super) fn resolve(
        mut self,
        g: &mut Game,
        prompt: Prompt,
        a: Action,
    ) -> Result<(), &'static str> {
        prompt.restore(g);
        if self.vera && a.site == prompt.site {
            self.vera = false;
            if !g.deal.runner.hand.is_empty() {
                Prompt {
                    step: Step::Vera(false, self),
                    ..prompt
                }
                .open(g);
                return Ok(());
            }
        } else if self.power && a.id == Some(g.identities[0]) {
            self.power = false;
            g.identity.power += 1;
        } else if self.tag.is_some() && a.id == self.tag {
            self.tag = None;
            g.side = Side::Runner;
            if crate::identity::take_tag(g)? {
                if self.pending() {
                    g.identity.breach_tag =
                        Some(crate::identity::BreachTag::Vera(Box::new(Prompt {
                            step: Step::VeraOrder(self),
                            ..prompt
                        })));
                }
                return Ok(());
            }
        } else {
            return Err("Missing Vera trigger");
        }
        self.next(g, prompt)
    }
}
