//! Test oracle for legacy browser selectors and recorded UI fixtures.
//! Runtime solution matching uses only the actor's typed offers in `menu`.
use super::*;

pub(super) fn decline_source(action: &Value) -> Option<&Value> {
    use trace7_rules::terms::DeclineScope::*;
    let mode = action["mode"].as_str()?;
    let scope = [Card, Trashes, Window, Encounter, Faceup]
        .into_iter()
        .find(|s| s.mode() == mode)?;
    action.get(if scope == Faceup {
        "accessSource"
    } else {
        "id"
    })
}

impl Print {
    pub(super) fn matches(&self, view: &Value, id: &Value, uid: &Value) -> bool {
        id == self.id.name()
            && self.uid.as_ref().is_none_or(|path| {
                location(view, path).is_some_and(|face| face["uid"] == *uid && face["id"] == *id)
            })
    }

    /// A funding account or a triggered subject carries only a handle. Resolve
    /// its visible face first. Portable paths disambiguate duplicate prints.
    pub(super) fn visible(&self, view: &Value, uid: &Value) -> bool {
        slot_of(view, uid)
            .and_then(|slot| location(view, &slot))
            .is_some_and(|face| self.matches(view, &face["id"], uid))
    }

    pub(super) fn action(&self, view: &Value, action: &Value) -> bool {
        if let Some(path) = &self.uid
            && (path.starts_with("pick.") || path.starts_with("top.") || path.starts_with("copy."))
        {
            return action["id"] == self.id.name() && action["pickSlot"] == *path;
        }
        self.matches(view, &action["id"], &action["card"])
    }
}

impl Target {
    pub(super) fn matches(&self, v: &Value, action: &Value) -> bool {
        match self {
            Self::Card(card) => card.action(v, action),
            Self::Slot {
                server,
                zone,
                position,
            } => {
                let Some(index) = position.checked_sub(1) else {
                    return false;
                };
                matches!(zone.as_str(), "root" | "ice")
                    && action["card"].is_string()
                    && v["servers"].as_array().is_some_and(|sites| {
                        sites
                            .iter()
                            .any(|s| s["id"] == *server && s[zone][index]["uid"] == action["card"])
                    })
            }
        }
    }
}

impl Command {
    pub(super) fn matches(&self, v: &Value, a: &Value) -> bool {
        use Command::*;
        let focus = &v["focus"];
        let focused = |p: &Print| p.matches(v, &focus["id"], &focus["uid"]);
        let access = |p: &Print| {
            if v["access"]["id"].is_string() {
                p.matches(v, &v["access"]["id"], &v["access"]["uid"])
            } else {
                focused(p)
            }
        };
        match self {
            Advance { card } => a["kind"] == "advance" && card.action(v, a),
            Score { card } => a["kind"] == "score" && card.action(v, a),
            Rez { card } => a["kind"] == "rez" && card.action(v, a),
            Play { card } => a["kind"] == "play" && card.action(v, a),
            Install {
                card,
                server,
                host: None,
            } => {
                // An effect may select the copy first and offer only
                // destinations. Playback records the focused copy in that
                // case. Never match a server alone or ignore a quoted UID.
                let target = if a["id"].is_string() || a["card"].is_string() {
                    (a["kind"] == "play" || a["pickPurpose"] == "install") && card.action(v, a)
                } else {
                    a["kind"] == "choice"
                        && a["pickPurpose"] == "install"
                        && a["server"].is_string()
                        && focused(card)
                };
                target
                    && server.as_deref()
                        == a["server"]
                            .as_str()
                            .or(a["fixedServer"].as_str())
                            .or(a["serverInstall"]["server"].as_str())
            }
            Pause { .. } | Timing { .. } | CancelOrder {} => false,
            EndTurn {} => a["kind"] == "end-turn",
            JackOut {} => a["kind"] == "jack-out",
            RemoveTag {} => a["kind"] == "remove-tag",
            Purge {} => a["kind"] == "purge",
            Expend { card } => a["kind"] == "expend" && card.action(v, a),
            Bid { contest, source } => {
                use trace7_live::manual::Contest;
                a["kind"] == "choice"
                    && a["mode"].is_number()
                    && source.as_ref().is_none_or(focused)
                    && match contest {
                        Contest::Psi => !v["psiBid"].is_null(),
                        Contest::Trace => !v["traceBid"].is_null(),
                        // The legacy browser did not encode sealed wagers.
                        Contest::Parity | Contest::Exact => false,
                    }
            }
            Pay {
                account, source, ..
            } => {
                a["kind"] == "choice"
                    && a["mode"].is_number()
                    && payment::unassigned(v)
                        .next()
                        .is_some_and(|s| payment::matches(v, s, account, source.as_ref()))
            }
            Credit {} => a["kind"] == "credit",
            Draw {} => a["kind"] == "draw",
            Run { server } => {
                (a["kind"] == "run" && a["server"] == *server)
                    || (a["pickPurpose"] == "run" && a["mode"] == *server)
            }
            Pass {} => a["kind"] == "continue",
            Approach { server, ice } => {
                a["kind"] == "continue"
                    && v["run"]["server"] == *server
                    && v["phase"] == "movement"
                    && v["window"].is_null()
                    && match (ice, approaching(v)) {
                        (None, None) => true,
                        (Some(Target::Card(p)), Some((_, q))) => p.matches(v, &q["id"], &q["uid"]),
                        (
                            Some(Target::Slot {
                                server: site,
                                zone,
                                position,
                            }),
                            Some((slot, q)),
                        ) => {
                            q["id"].is_null()
                                && site == server
                                && zone == "ice"
                                && slot == *position
                        }
                        _ => false,
                    }
            }
            Steal {
                card,
                access_cost: None,
            } => a["access"] == "steal" && access(card),
            Leave { card } => a["access"] == "leave" && access(card),
            Trash {
                card,
                source,
                access_cost: None,
            } => {
                if a["kind"] == "trash-resource" {
                    return source.is_none() && card.action(v, a);
                }
                a["access"] == "trash"
                    && access(card)
                    && match source {
                        None => a["accessSource"].is_null(),
                        Some(s) => s.matches(v, &a["accessSource"], &a["accessUid"]),
                    }
            }
            Choice {
                source,
                purpose,
                mode,
                amount,
                server,
                answer,
            } => {
                a["kind"] == "choice"
                    && !a["subIndex"].is_number()
                    && !(a["pickPurpose"] == "fireSub" && a["mode"].is_number())
                    && source.as_ref().is_none_or(|s| {
                        if let Some(id) = decline_source(a) {
                            s.matches(v, id, &Value::Null)
                        } else {
                            focused(s)
                        }
                    })
                    && purpose.as_deref() == a["pickPurpose"].as_str()
                    && *answer == a["answer"].as_bool()
                    && match (amount, server, mode) {
                        // The portable format normalizes decimal option keys
                        // to numbers.
                        (Some(n), None, None) => {
                            a["mode"] == *n
                                || a["mode"].as_str().is_some_and(|s| {
                                    (1..=6).contains(&s.len())
                                        && s.bytes().all(|b| b.is_ascii_digit())
                                        && s.parse::<u16>() == Ok(*n)
                                })
                        }
                        (None, Some(site), None) => {
                            a["mode"] == *site || a["server"] == *site
                                // The portable central access choice records the attacked
                                // server, even when the actual breach was redirected.
                                || (purpose.as_deref() == Some("access")
                                    && a["mode"].is_null() && a["server"].is_null()
                                    && a["card"].is_null() && a["id"].is_null()
                                    && a["cardPick"] != true
                                    && v["run"]["server"] == *site)
                        }
                        (None, None, Some(id)) => a["mode"] == *id,
                        (None, None, None) => a["mode"].is_null() && a["subIndex"].is_null(),
                        _ => false,
                    }
            }
            // These operands did not exist on the legacy browser menu.
            Install { host: Some(_), .. }
            | Steal {
                access_cost: Some(_),
                ..
            }
            | Trash {
                access_cost: Some(_),
                ..
            }
            | Ability {
                access_cost: Some(_),
                ..
            } => false,
            Ability {
                access_cost: None,
                source,
                target,
                mode,
                index,
            } => {
                let offered = a["abilityMode"]
                    .as_str()
                    .or_else(|| (a["dynamic"] == "pump").then_some("pump"))
                    .or_else(|| a["breakCount"].is_number().then_some("break"));
                let subject = a.get("target").or_else(|| a.get("triggerSubject"));
                if let Some(p) = target {
                    let Some(uid) = subject else { return false };
                    if !p.visible(v, uid) {
                        return false;
                    }
                } else if subject.is_some() {
                    return false;
                }
                (a["triggerSubject"].is_string()
                    || matches!(
                        a["kind"].as_str(),
                        Some("ability" | "runner-ability" | "dynamic-ability")
                    ))
                    && a["dynamic"] != "auto-pump-and-break"
                    && source.action(v, a)
                    && mode.as_deref() == offered
                    && *index == a["abilityIndex"].as_u64().map(|n| n as usize)
            }
            Select {
                source,
                purpose,
                targets,
            } => {
                let [target] = targets.as_slice() else {
                    return false;
                };
                matches!(a["kind"].as_str(), Some("select" | "choice"))
                    && source.as_ref().is_none_or(focused)
                    && purpose.as_deref() == a["pickPurpose"].as_str()
                    && target.matches(v, a)
            }
            Subtypes { source, types } => {
                let message = &a["message"];
                source.as_ref().is_none_or(focused)
                    && !types.is_empty()
                    && match message["kind"].as_str() {
                        Some("iceType") => types.len() == 1 && message["type"] == types[0],
                        Some("iceTypes") => message["types"]
                            .as_array()
                            .is_some_and(|v| v.iter().eq(types)),
                        _ => false,
                    }
            }
            Subroutine {
                ice,
                index,
                effect,
                breaker,
            } => {
                if effect == "keep" {
                    if !breaker.as_ref().is_some_and(|tool| tool.action(v, a)) {
                        return false;
                    }
                } else if breaker.is_some() {
                    return false;
                }
                if let Some(actual) = a["rowOperation"].as_str()
                    && effect != actual
                    && !(effect == "fire" && actual == "copy")
                {
                    return false;
                }
                // Some effects fire a printed subroutine outside an encounter.
                // The legal offer then belongs to the focused ice. A nested
                // encounter can still have a different current ice.
                if matches!(effect.as_str(), "fire" | "copy")
                    && a["pickPurpose"] == "fireSub"
                    && focused_ice(v).is_some()
                {
                    return a["kind"] == "choice"
                        && focused(ice)
                        && a.get("subIndex").unwrap_or(&a["mode"]) == index;
                }
                let Some(live) = current_ice(v) else {
                    return false;
                };
                if matches!(effect.as_str(), "order" | "keep" | "keep-paid") {
                    let field = if effect == "order" {
                        "orderSub"
                    } else {
                        "exceptSub"
                    };
                    return a[field] == *index && ice.matches(v, &live["id"], &live["uid"]);
                }
                let row = &live["subs"][*index];
                a["kind"] == "choice"
                    && match effect.as_str() {
                        "break" => a["subIndex"] == *index && a["pickPurpose"] != "fireSub",
                        "fire" | "copy" => {
                            a["pickPurpose"] == "fireSub"
                                && a.get("subIndex").unwrap_or(&a["mode"]) == index
                        }
                        _ => false,
                    }
                    && ice.matches(v, &live["id"], &live["uid"])
                    && row["broken"] == false
                    && row["fired"] == false
            }
            Break {
                ice,
                breaker,
                subroutines,
                break_counter,
                counter_boost,
            } => {
                let Some(live) = current_ice(v) else {
                    return false;
                };
                a["kind"] == "dynamic-ability"
                    && a["dynamic"] == "auto-pump-and-break"
                    && a["breakCounter"] == json!(break_counter)
                    && a["counterBoost"] == json!(counter_boost)
                    && breaker.action(v, a)
                    && ice.matches(v, &live["id"], &live["uid"])
                    && !subroutines.is_empty()
                    && live["subs"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .filter_map(|(i, row)| {
                            (row["broken"] != true && row["fired"] != true).then_some(i)
                        })
                        .eq(subroutines.iter().copied())
            }
        }
    }
}

impl Step {
    pub(in super::super) fn resolve(&self, v: &Value) -> Option<usize> {
        if self.bundle.is_some()
            || matches!(
                self.command,
                Command::Pay {
                    remaining: Some(_),
                    ..
                }
            )
        {
            return None;
        }
        self.index(v)
    }

    pub(super) fn index(&self, v: &Value) -> Option<usize> {
        if v["side"] != self.actor.name() {
            return None;
        }
        let mut choices = v["actions"]
            .as_array()?
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                if matches!(self.command, Command::Bid { .. } | Command::Pay { .. }) {
                    return self.credits.is_some_and(|n| n >= 0 && a["mode"] == n)
                        && self.clicks.is_none()
                        && self.command.matches(v, a);
                }
                // Browser labels omit the ordinary click on basic runs
                // and plays. A later destination pick has no basic click.
                let default_clicks = u64::from(matches!(a["kind"].as_str(), Some("run" | "play")));
                self.credits.is_none_or(|n| {
                    a["creditCost"]
                        .as_i64()
                        .or(a["installCost"].as_i64())
                        .unwrap_or(0)
                        == i64::from(n)
                }) && self.clicks.is_none_or(|n| {
                    a["clickCost"].as_u64().unwrap_or(default_clicks) == u64::from(n)
                }) && self.command.matches(v, a)
            });
        let first = choices.next()?;
        let Some(variant) = &self.variant else {
            return choices.next().is_none().then_some(first.0);
        };
        let Some(second) = choices.next() else {
            // The exact subject must still match. A collision-only
            // variant cannot authorize the sole remaining button.
            return (first.1["boundVariant"] == true && first.1["variant"] == *variant)
                .then_some(first.0);
        };
        let mut resolved = [first, second]
            .into_iter()
            .chain(choices)
            .filter(|(_, row)| row["variant"] == *variant);
        let (index, _) = resolved.next()?;
        resolved.next().is_none().then_some(index)
    }
}
