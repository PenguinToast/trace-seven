//! Expectations from auditIceRows.test.ts, grouped by effect. Each pair is a
//! physical print and a one-based printed row number, including duplicate rows.
use super::*;

macro_rules! rows {
    ($condition:expr, { $($fields:tt)* }, [$($cases:tt)*]) => {
        check_rows($condition, Outcome { $($fields)*, ..Default::default() }, &[$($cases)*])
    };
}

pub(super) fn printed_cases() {
    rows!(Always, { ended: true }, [
        ("ablative_barrier", 1), ("afshar", 2), ("akhet", 2), ("ansel_2_0", 4), ("biawak", 3),
        ("bran_1_0", 2), ("bran_1_0", 3), ("capacitor", 2), ("descent", 1), ("flyswatter", 1),
        ("hafrun", 1), ("hagen", 2), ("hakarl_1_0", 2), ("ivik", 2), ("kessleroid", 1),
        ("kessleroid", 2), ("klevetnik", 1), ("knowledge_seeker", 3), ("logjam", 2), ("logjam", 3),
        ("m_i_c", 3), ("maskirovka", 2), ("mestnichestvo", 2), ("n_pot", 1), ("palisade", 1),
        ("pharos", 2), ("pharos", 3), ("ping", 1), ("reverb", 1), ("reverb", 2), ("sandstone", 1),
        ("scatter_field", 2), ("sleipnir", 3), ("tatu_bola", 1), ("tocsin", 2), ("tocsin", 3),
        ("tyr", 3), ("archer", 4), ("asteroid_belt", 1), ("authenticator", 2), ("bailiff", 1),
        ("bastion", 1), ("battlement", 1), ("battlement", 2), ("blockchain", 2),
        ("border_control", 2), ("changeling", 1), ("chimera", 1), ("chiyashi", 3), ("conundrum", 3),
        ("curtain_wall", 1), ("curtain_wall", 2), ("curtain_wall", 3), ("data_loop", 2),
        ("datapike", 2), ("eli_1_0", 1), ("eli_1_0", 2), ("eli_2_0", 2), ("eli_2_0", 3),
        ("enigma", 2), ("envelope", 2), ("fenris", 2), ("fire_wall", 1), ("galahad", 1),
        ("gatekeeper", 2), ("guard", 1), ("hadrians_wall", 1), ("hadrians_wall", 2),
        ("hailstorm", 2), ("heimdall_1_0", 2), ("heimdall_1_0", 3), ("heimdall_2_0", 3),
        ("himitsu_bako", 1), ("hive", 1), ("hive", 2), ("hive", 3), ("hive", 4), ("hive", 5),
        ("ice_wall", 1), ("iq", 1), ("kakugo", 1), ("little_engine", 1), ("little_engine", 2),
        ("lotus_field", 1), ("magnet", 1), ("markus_1_0", 2), ("meru_mati", 1),
        ("mother_goddess", 1), ("najja_1_0", 1), ("najja_1_0", 2), ("next_bronze", 1),
        ("oduduwa", 1), ("oduduwa", 2), ("orion", 3), ("paper_wall", 1), ("quandary", 1),
        ("quicksand", 1), ("rainbow", 1), ("rototurret", 2), ("seidr_adaptive_barrier", 1),
        ("self_adapting_code_wall", 1), ("spiderweb", 1), ("spiderweb", 2), ("spiderweb", 3),
        ("thimblerig", 1), ("tmi", 1), ("tollbooth", 1), ("vanilla", 1), ("viktor_1_0", 2),
        ("viktor_2_0", 2), ("wall_of_static", 1), ("wall_of_thorns", 2), ("wraparound", 1),
        ("reboot_heimdall_1_0", 2), ("reboot_heimdall_1_0", 3), ("reboot_viktor_1_0", 2),
        ("reboot_rototurret", 2), ("reboot_wall_of_thorns", 2), ("reboot_hadrians_wall", 1),
        ("reboot_hadrians_wall", 2), ("reboot_tmi", 1), ("reboot_chimera", 1),
        ("reboot_heimdall_2_0", 3), ("reboot_viktor_2_0", 2), ("reboot_datapike", 2),
        ("reboot_fenris", 2), ("reboot_guard", 1), ("reboot_rainbow", 1), ("reboot_iq", 1),
        ("reboot_changeling", 1), ("reboot_markus_1_0", 2), ("reboot_fire_wall", 1),
        ("reboot_little_engine", 1), ("reboot_little_engine", 2), ("reboot_bouncer", 2),
        ("reboot_kwolek", 1), ("reboot_thicket", 1), ("reboot_thicket", 2), ("reboot_kyuudoka", 4),
        ("reboot_anklebiter", 2), ("reboot_bailiff", 1), ("reboot_tulpa", 1),
        ("reboot_almenara", 1), ("reboot_mind_maze", 1), ("reboot_monarch", 2),
        ("reboot_blockade", 1), ("reboot_blockade", 2), ("reboot_blockade", 3),
        ("reboot_injunction", 1), ("reboot_injunction", 2),
    ]);
    rows!(Always, { runner: -2 }, [
        ("afshar", 1), ("syailendra", 2), ("tocsin", 1), ("valentao", 2), ("vampyronassa", 1),
        ("veritas", 2),
    ]);
    rows!(Always, { damage: 1 }, [
        ("anemone", 1), ("doomscroll", 2), ("phoneutria", 1), ("phoneutria", 2), ("piranhas", 2),
        ("saisentan", 1), ("saisentan", 2), ("saisentan", 3), ("syailendra", 3), ("tithe", 1),
        ("aiki", 2), ("aiki", 3), ("anansi", 3), ("envelope", 1), ("machicolation_b", 3),
        ("mamba", 1), ("swordsman", 2), ("tsurugi", 2), ("tsurugi", 3), ("tsurugi", 4),
        ("yagura", 2), ("reboot_tsurugi", 2), ("reboot_tsurugi", 3), ("reboot_tsurugi", 4),
        ("reboot_mamba", 1), ("reboot_kyuudoka", 2), ("reboot_kyuudoka", 3), ("reboot_monarch", 1),
        ("reboot_monarch", 3),
    ]);
    rows!(Always, { trash: Some("corroder") }, [
        ("ansel_1_0", 1), ("ansel_2_0", 1), ("anvil", 2), ("bloop", 2), ("bloop", 3),
        ("bumi_1_0", 1), ("cloud_eater", 1), ("sorocaban_blade", 3), ("stavka", 1), ("stavka", 2),
        ("trebuchet", 1), ("archer", 2), ("archer", 3), ("bulwark", 1), ("cobra", 1),
        ("conundrum", 1), ("enforcer_1_0", 1), ("grim", 1), ("holmegaard", 2), ("ichi_1_0", 1),
        ("ichi_1_0", 2), ("ichi_2_0", 1), ("ichi_2_0", 2), ("lancelot", 1), ("lycan", 1),
        ("machicolation_a", 1), ("machicolation_a", 2), ("markus_1_0", 1), ("nebula", 1),
        ("negotiator", 2), ("next_diamond", 3), ("orion", 1), ("rototurret", 1), ("sapper", 1),
        ("tithonium", 1), ("tithonium", 2), ("tribunal", 1), ("tribunal", 2), ("tribunal", 3),
        ("reboot_rototurret", 1), ("reboot_ichi_2_0", 1), ("reboot_ichi_2_0", 2),
        ("reboot_grim", 1), ("reboot_lycan", 1), ("reboot_markus_1_0", 1), ("reboot_negotiator", 2),
        ("reboot_enforcer_1_0", 1),
    ]);
    rows!(Always, { corp: 1, runner: -1 }, [
        ("anvil", 1), ("blockchain", 1),
    ]);
    rows!(Credits(2), { damage: 1 }, [
        ("attini", 1), ("attini", 2), ("attini", 3),
    ]);
    rows!(Always, { damage: 3 }, [
        ("bathynomus", 1), ("cloud_eater", 3), ("neural_katana", 1), ("reboot_neural_katana", 1),
    ]);
    rows!(Always, { damage: 1, core: 1 }, [
        ("bloop", 1), ("bumi_1_0", 2), ("hakarl_1_0", 1), ("enforcer_1_0", 2), ("fairchild_2_0", 3),
        ("fenris", 1), ("heimdall_1_0", 1), ("heimdall_2_0", 1), ("janus_1_0", 1), ("janus_1_0", 2),
        ("janus_1_0", 3), ("janus_1_0", 4), ("next_diamond", 1), ("next_diamond", 2),
        ("viktor_1_0", 1), ("reboot_heimdall_1_0", 1), ("reboot_viktor_1_0", 1),
        ("reboot_janus_1_0", 1), ("reboot_janus_1_0", 2), ("reboot_janus_1_0", 3),
        ("reboot_janus_1_0", 4), ("reboot_heimdall_2_0", 1), ("reboot_fenris", 1),
        ("reboot_enforcer_1_0", 2), ("reboot_vulcan_1_0", 1), ("reboot_vulcan_1_0", 2),
    ]);
    rows!(Always, { damage: 2 }, [
        ("boto", 1), ("empiricist", 3), ("ivik", 1), ("karuna", 2), ("lionsmane", 1), ("seraph", 2),
        ("unsmiling_tsarevna", 2), ("vampyronassa", 3), ("chiyashi", 1), ("chiyashi", 2),
        ("chrysalis", 1), ("cobra", 2), ("merlin", 1), ("wall_of_thorns", 1),
        ("reboot_wall_of_thorns", 1), ("reboot_cocytus", 1),
    ]);
    rows!(Always, { tags: 2 }, [
        ("cloud_eater", 2),
    ]);
    rows!(Always, { corp: 2, runner: 1 }, [
        ("congratulations", 1),
    ]);
    rows!(Always, { tags: 1 }, [
        ("doomscroll", 1), ("f2p", 2), ("hammer", 1), ("jaguarundi", 1), ("pharos", 1),
        ("seraph", 3), ("starlit_knight", 1), ("starlit_knight", 2), ("unsmiling_tsarevna", 1),
        ("vasilisa", 1), ("sherlock_2_0", 3), ("reboot_red_carpet", 1), ("reboot_red_carpet", 2),
    ]);
    rows!(Always, { damage: 1, tags: 1 }, [
        ("empiricist", 2),
    ]);
    rows!(Always, { self_trash: true }, [
        ("envelopment", 1),
    ]);
    rows!(Credits(3), { trash: Some("corroder") }, [
        ("event_horizon", 1),
    ]);
    rows!(Credits(3), { ended: true }, [
        ("event_horizon", 2), ("gold_farmer", 1), ("gold_farmer", 2), ("grubber", 1),
        ("grubber", 2), ("wotan", 2), ("reboot_wotan", 2),
    ]);
    rows!(Always, { corp: 1, draw: 1 }, [
        ("flywheel", 1), ("flywheel", 2),
    ]);
    rows!(Credits(4), { tags: 1 }, [
        ("funhouse", 1),
    ]);
    rows!(Credits(3), { tags: 1 }, [
        ("lamplighter", 1),
    ]);
    rows!(Tagged, { ended: true }, [
        ("lamplighter", 2), ("data_loop", 1), ("data_ward", 1), ("data_ward", 2), ("data_ward", 3),
        ("data_ward", 4), ("ip_block", 2), ("muckraker", 4), ("pachinko", 1), ("pachinko", 2),
        ("reboot_muckraker", 4), ("reboot_pachinko", 1), ("reboot_pachinko", 2),
    ]);
    rows!(Tagged, { damage: 1, core: 1 }, [
        ("jaguarundi", 2),
    ]);
    rows!(Credits(3), { damage: 2 }, [
        ("lionsmane", 2),
    ]);
    rows!(Always, { corp: 2, ended: true }, [
        ("logjam", 1), ("bulwark", 2), ("bulwark", 3),
    ]);
    rows!(Credits(2), { ended: true }, [
        ("loot_box", 1),
    ]);
    rows!(Always, { clicks: -1 }, [
        ("m_i_c", 1), ("m_i_c", 2), ("vertigo", 1), ("conundrum", 2), ("enigma", 1),
        ("hourglass", 1), ("hourglass", 2), ("hourglass", 3), ("tapestry", 1), ("weir", 1),
        ("reboot_hourglass", 1), ("reboot_hourglass", 2), ("reboot_hourglass", 3),
    ]);
    rows!(Always, { corp: 2 }, [
        ("maskirovka", 1), ("valentao", 1), ("vampyronassa", 2), ("archer", 1),
        ("authenticator", 1), ("herald", 1), ("negotiator", 1), ("shadow", 1), ("veritas", 1),
        ("reboot_shadow", 1), ("reboot_negotiator", 1), ("reboot_bouncer", 1),
    ]);
    rows!(Always, { runner: -3 }, [
        ("mestnichestvo", 1), ("seraph", 1), ("whitespace", 1), ("slot_machine", 1),
    ]);
    rows!(Credits(1), { ended: true }, [
        ("paywall", 1), ("endless_eula", 1), ("endless_eula", 2), ("endless_eula", 3),
        ("endless_eula", 4), ("endless_eula", 5), ("endless_eula", 6), ("pop_up_window", 1),
    ]);
    rows!(Always, { draw: 1 }, [
        ("piranhas", 1), ("sleipnir", 1), ("eli_2_0", 1), ("tapestry", 2), ("reboot_kyuudoka", 1),
    ]);
    rows!(Clicks(1), { ended: true }, [
        ("pulse", 2),
    ]);
    rows!(Always, { runner: -1 }, [
        ("rime", 1), ("virtual_service_agent", 1), ("reboot_caterpillar", 1),
    ]);
    rows!(Always, { trash: Some("daily_casts") }, [
        ("sorocaban_blade", 1), ("machicolation_b", 1), ("machicolation_b", 2),
    ]);
    rows!(Always, { trash: Some("desperado") }, [
        ("sorocaban_blade", 2), ("enforcer_1_0", 3), ("machicolation_a", 3), ("zed_2_0", 1),
        ("zed_2_0", 2), ("reboot_enforcer_1_0", 3),
    ]);
    rows!(Always, { corp: 1 }, [
        ("tithe", 2),
    ]);
    rows!(Always, { corp: 1, ended: true }, [
        ("tree_line", 1), ("reboot_billboard", 1),
    ]);
    rows!(Always, { damage: 2, core: 2 }, [
        ("tyr", 1),
    ]);
    rows!(Always, { trash: Some("corroder"), corp: 3 }, [
        ("tyr", 2),
    ]);
    rows!(Always, { draw: 2 }, [
        ("unsmiling_tsarevna", 3),
    ]);
    rows!(Always, { tags: 1, self_trash: true }, [
        ("vicsek", 2),
    ]);
    rows!(Trace(4), { trash: Some("corroder") }, [
        ("winchester", 1), ("assassin", 2), ("reboot_burke_bugs", 1),
    ]);
    rows!(Trace(3), { trash: Some("desperado") }, [
        ("winchester", 2),
    ]);
    rows!(Trace(5), { damage: 3 }, [
        ("assassin", 1),
    ]);
    rows!(Trace(0), { trash: Some("corroder") }, [
        ("burke_bugs", 1),
    ]);
    rows!(Trace(3), { corp: 3 }, [
        ("caduceus", 1),
    ]);
    rows!(Trace(2), { ended: true }, [
        ("caduceus", 2),
    ]);
    rows!(Always, { corp: 2, runner: 2 }, [
        ("chetana", 1),
    ]);
    rows!(Always, { damage: 1, self_trash: true }, [
        ("data_mine", 1),
    ]);
    rows!(Trace(3), { power: 1 }, [
        ("data_raven", 1), ("snoop", 1),
    ]);
    rows!(Always, { damage: 1, runner: -2 }, [
        ("dna_tracker", 1), ("dna_tracker", 2), ("dna_tracker", 3),
    ]);
    rows!(Trace(2), { tags: 1, ended: true }, [
        ("draco", 1),
    ]);
    rows!(Trace(4), { damage: 1, core: 1 }, [
        ("executive_functioning", 1), ("vikram_1_0", 2), ("vikram_1_0", 3),
    ]);
    rows!(Credits(4), { ended: true }, [
        ("fairchild", 1), ("fairchild", 2),
    ]);
    rows!(Always, { power: 1 }, [
        ("free_lunch", 1), ("free_lunch", 2),
    ]);
    rows!(Trace(7), { tags: 1 }, [
        ("gutenberg", 1),
    ]);
    rows!(Always, { damage: 1, core: 1, ended: true }, [
        ("heimdall_2_0", 2), ("reboot_heimdall_2_0", 2),
    ]);
    rows!(Trace(3), { tags: 1 }, [
        ("hunter", 1), ("ip_block", 1), ("muckraker", 3), ("news_hound", 1), ("shadow", 2),
        ("reboot_shadow", 2), ("reboot_hunter", 1), ("reboot_muckraker", 3),
        ("reboot_news_hound", 1),
    ]);
    rows!(Trace(1), { damage: 1, core: 1, tags: 1 }, [
        ("ichi_1_0", 3),
    ]);
    rows!(Trace(3), { damage: 1, core: 1, tags: 1 }, [
        ("ichi_2_0", 3), ("reboot_ichi_2_0", 3),
    ]);
    rows!(Always, { trash: Some("corroder"), self_trash: true }, [
        ("its_a_trap", 1), ("reboot_its_a_trap", 1),
    ]);
    rows!(Always, { trash: Some("desperado"), self_trash: true }, [
        ("lab_dog", 1), ("reboot_lab_dog", 1),
    ]);
    rows!(Always, { runner: 5 }, [
        ("little_engine", 3),
    ]);
    rows!(Always, { runner: -3, ended: true }, [
        ("machicolation_a", 4),
    ]);
    rows!(Always, { clicks: -1, ended: true }, [
        ("machicolation_b", 4),
    ]);
    rows!(Trace(1), { ended: true }, [
        ("macrophage", 4),
    ]);
    rows!(Trace(2), { tags: 1 }, [
        ("matrix_analyzer", 1), ("muckraker", 2), ("veritas", 3), ("reboot_muckraker", 2),
    ]);
    rows!(Trace(1), { tags: 1 }, [
        ("muckraker", 1), ("reboot_muckraker", 1),
    ]);
    rows!(Always, { damage: 1, core: 1, draw: 1 }, [
        ("nerine_2_0", 1), ("nerine_2_0", 2),
    ]);
    rows!(Credits(1), { damage: 1 }, [
        ("pup", 1), ("pup", 2), ("reboot_mastiff", 1), ("reboot_mastiff", 2), ("reboot_mastiff", 3),
    ]);
    rows!(Trace(4), { ended: true }, [
        ("resistor", 1), ("uroboros", 2), ("reboot_uroboros", 2), ("reboot_resistor", 1),
    ]);
    rows!(Trace(1), { damage: 1 }, [
        ("shinobi", 1), ("reboot_shinobi", 1),
    ]);
    rows!(Trace(2), { damage: 2 }, [
        ("shinobi", 2), ("reboot_shinobi", 2),
    ]);
    rows!(Trace(3), { damage: 3, ended: true }, [
        ("shinobi", 3), ("reboot_shinobi", 3),
    ]);
    rows!(Always, { corp: 5, self_trash: true }, [
        ("special_offer", 1), ("reboot_special_offer", 1),
    ]);
    rows!(Always, { trash: Some("crypsis") }, [
        ("swordsman", 1),
    ]);
    rows!(Trace(4), { tags: 1 }, [
        ("sync_bre", 1), ("reboot_matrix_analyzer", 1), ("reboot_foxtrot", 1),
    ]);
    rows!(Always, { trash: Some("daily_casts"), ended: true }, [
        ("tithonium", 3),
    ]);
    rows!(Clicks(3), { ended: true }, [
        ("turing", 1),
    ]);
    rows!(Trace(5), { tags: 1 }, [
        ("turnpike", 1),
    ]);
    rows!(Trace(2), { power: 1 }, [
        ("viktor_2_0", 1), ("reboot_viktor_2_0", 1),
    ]);
    rows!(Trace(3), { clicks: -1 }, [
        ("viper", 1),
    ]);
    rows!(Trace(3), { ended: true }, [
        ("viper", 2),
    ]);
    rows!(Clicks(2), { ended: true }, [
        ("wotan", 1), ("reboot_wotan", 1),
    ]);
    rows!(Always, { damage: 2, self_trash: true }, [
        ("reboot_data_mine", 1),
    ]);
    rows!(Trace(3), { tags: 1, ended: true }, [
        ("reboot_draco", 1),
    ]);
    rows!(Trace(5), { power: 1 }, [
        ("reboot_snoop", 1),
    ]);
    rows!(Always, { runner: 4 }, [
        ("reboot_little_engine", 3),
    ]);
    rows!(Always, { corp: 3, draw: 1 }, [
        ("reboot_snickerdoodle", 1),
    ]);
    rows!(Trace(6), { ended: true }, [
        ("reboot_doublespeak", 1),
    ]);
}

pub(super) fn break_cases() {
    check_breaks(
        Clicks(1),
        1,
        &[
            "ansel_1_0",
            "bran_1_0",
            "bumi_1_0",
            "hakarl_1_0",
            "tyr",
            "eli_1_0",
            "enforcer_1_0",
            "fairchild_1_0",
            "heimdall_1_0",
            "hudson_1_0",
            "ichi_1_0",
            "janus_1_0",
            "kamali_1_0",
            "markus_1_0",
            "najja_1_0",
            "ravana_1_0",
            "sherlock_1_0",
            "vikram_1_0",
            "viktor_1_0",
            "zed_1_0",
            "reboot_heimdall_1_0",
            "reboot_viktor_1_0",
            "reboot_janus_1_0",
            "reboot_sherlock_1_0",
            "reboot_zed_1_0",
            "reboot_hudson_1_0",
            "reboot_markus_1_0",
            "reboot_enforcer_1_0",
            "reboot_waldemar_1_0",
            "reboot_vulcan_1_0",
        ],
    );
    check_breaks(
        Clicks(2),
        2,
        &[
            "ansel_2_0",
            "eli_2_0",
            "fairchild_2_0",
            "heimdall_2_0",
            "ichi_2_0",
            "nerine_2_0",
            "sherlock_2_0",
            "viktor_2_0",
            "zed_2_0",
            "reboot_heimdall_2_0",
            "reboot_ichi_2_0",
            "reboot_viktor_2_0",
        ],
    );
    check_breaks(Credits(2), 1, &["f2p", "negotiator", "reboot_negotiator"]);
    check_breaks(Credits(3), 1, &["n_pot"]);
    check_breaks(Clicks(3), 3, &["fairchild_3_0"]);
}
