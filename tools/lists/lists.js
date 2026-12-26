// The engine's hand-written lists that stand for a Showdown flag or property. `is` picks the names out of a Showdown dex;
// `has` names one member, to tell the list from others in the same function; `allow` lets a name be in it that Showdown lacks, `okay` lets one be left
// out, each with its reason; `only` picks the mods in which the list matters.
'use strict';

const B = 'battle.rs';
const list = kind => (file, fn, has, title, is, more) => ({ kind, file, fn, has, title, is, ...more });
const [moves, abilities, items] = ['moves', 'abilities', 'items'].map(k => list(k));
const legalAbility = (dex, id) => dex.species.all().some(s => !s.isNonstandard && Object.values(s.abilities).some(a => dex.abilities.get(a).id === id));
const flag = name => x => !!x.flags[name];

/** Whether an array inside an ability's handler, like `const noModifyType = ['judgment', ...]`, names the move. */
const inHandler = (ability, handler, array) => (x, dex) => {
	const body = String(dex.abilities.get(ability)[handler]).match(new RegExp(`${array} = (\\[[^\\]]*\\])`));
	if (!body) throw new Error(`no ${array} in ${ability}.${handler}`);
	return [...body[1].matchAll(/["']([a-z0-9]+)["']/g)].some(m => m[1] === x.id);
};

module.exports = [
	// Move flags.
	moves(B, 'move_is_defrost', 'scald', 'flags.defrost', flag('defrost')),
	moves(B, 'move_thaws_target', 'scald', 'thawsTarget', m => m.thawsTarget),
	moves(B, 'resolve_status_move_inner', 'encore', 'flags.failencore', flag('failencore')),
	moves(B, 'sleep_talk_excluded', 'belch', 'flags.nosleeptalk or charge', m => m.flags.nosleeptalk || m.flags.charge),
	moves(B, 'copycat_fails', 'belch', 'flags.failcopycat', flag('failcopycat')),
	moves(B, 'mimic_fails', 'mimic', 'flags.failmimic', flag('failmimic')),
	moves(B, 'move_fails_instruct', 'belch', 'flags.failinstruct, charge or recharge', m => m.flags.failinstruct || m.flags.charge || m.flags.recharge),
	moves(B, 'resolve_status_move_inner', 'sketch', 'flags.nosketch', flag('nosketch'), { without: 'encore' }),
	moves(B, 'status_bypasses_sub', 'taunt', 'flags.bypasssub on a status move without the sound flag', m => m.flags.bypasssub && m.category === 'Status' && !m.flags.sound,
		{ allow: m => m.flags.bypasssub }),
	moves(B, 'new_for_action', 'hyperspacefury', 'flags.bypasssub on a damaging move without the sound flag', m => m.flags.bypasssub && m.category !== 'Status' && !m.flags.sound),
	moves(B, 'is_sound_move', 'boomburst', 'flags.sound', flag('sound'),
		// Asked for damaging moves and for Throat Spray, which Champions does not have; Dragon Cheer has the flag only there.
		{ okay: m => m.id === 'dragoncheer' }),
	moves(B, 'pressure_extra_pp', 'spikes', 'flags.mustpressure', flag('mustpressure')),
	moves(B, 'gravity_stops_move', 'fly', 'flags.gravity', flag('gravity')),
	moves(B, 'run_called_move_at', 'fly', 'flags.gravity', flag('gravity')),
	moves('ps_request.rs', 'ps_move_disabled', 'fly', 'flags.gravity', flag('gravity')),
	moves(B, 'is_pledge', 'firepledge', 'flags.pledgecombo', flag('pledgecombo')),
	moves(B, 'is_recharge_move', 'hyperbeam', 'flags.recharge', flag('recharge')),
	moves('pokemon.rs', 'hits_minimized', 'stomp', 'flags.minimize', flag('minimize')),
	moves(B, 'resolve_move_inner', 'dragondarts', 'no second hit from Parental Bond', m => m.flags.noparentalbond || m.flags.charge || m.flags.futuremove || m.ohko,
		// Beat Up sets its hits in onModifyMove.
		{ allow: m => m.id === 'beatup', only: dex => legalAbility(dex, 'parentalbond') }),
	// Move properties.
	moves(B, 'will_crit', 'wickedblow', 'willCrit', m => m.willCrit),
	moves(B, 'resolve_move_inner', 'wickedblow', 'willCrit', m => m.willCrit),
	moves('ability.rs', 'run_start', 'fissure', 'ohko', m => m.ohko),
	moves(B, 'resolve_move_inner', 'fissure', 'ohko', m => m.ohko, { without: 'dragondarts' }),
	moves(B, 'apply_self_effects', 'fissure', 'ohko', m => m.ohko),
	moves('item.rs', 'is_fixed_damage_move', 'superfang', 'damage or damageCallback', m => m.damage || m.damageCallback),
	moves(B, 'resolve_move_inner', 'highjumpkick', 'hasCrashDamage', m => m.hasCrashDamage),
	moves('damage.rs', 'ignores_defensive_boosts', 'sacredsword', 'ignoreDefensive', m => m.ignoreDefensive),
	moves('ps_events.rs', 'ps_accuracy_boost_ties', 'sacredsword', 'ignoreDefensive', m => m.ignoreDefensive),
	moves(B, 'set_ignore_ability', 'sunsteelstrike', 'ignoreAbility', m => m.ignoreAbility),
	moves(B, 'resolve_move_inner', 'psyshock', 'overrideDefensiveStat', m => m.overrideDefensiveStat),
	moves(B, 'roll_multiaccuracy_or_break', 'tripleaxel', 'multiaccuracy', m => m.multiaccuracy),
	moves(B, 'apply_partial_trap', 'infestation', "volatileStatus 'partiallytrapped'", m => m.volatileStatus === 'partiallytrapped'),
	moves(B, 'mid_turn_picks_into', 'uturn', 'selfSwitch', m => m.selfSwitch,
		// Its picks, the fainted ones, are the arm above.
		{ okay: m => m.id === 'revivalblessing' }),
	moves(B, 'is_stall_prepare_hit_move', 'protect', 'stallingMove', m => m.stallingMove),
	moves(B, 'protean_prepare_hit', 'metronome', 'callsMove', m => m.callsMove),
	moves(B, 'metronome_item_try_move', 'copycat', 'callsMove', m => m.callsMove),
	moves('team.rs', 'boosted_max_pp', 'sketch', 'noPPBoosts', m => m.noPPBoosts),
	moves('team.rs', 'champions_max_pp', 'struggle', 'noPPBoosts', m => m.noPPBoosts),
	moves('damage.rs', 'normalizes', 'judgment', "Normalize's noModifyType", inHandler('normalize', 'onModifyType', 'noModifyType')),
	moves('damage.rs', 'move_type_in_ctx', 'judgment', "Pixilate's noModifyType", inHandler('pixilate', 'onModifyType', 'noModifyType')),
	moves('damage.rs', 'calculate_damage_with_bp', 'judgment', "Pixilate's noModifyType", inHandler('pixilate', 'onModifyType', 'noModifyType')),
	moves(B, 'priority_block_holder', 'perishsong', "Dazzling's targetAllExceptions", inHandler('dazzling', 'onFoeTryMove', 'targetAllExceptions')),
	// Ability flags.
	abilities('ability.rs', 'is_untraceable_ability', 'imposter', 'flags.notrace', flag('notrace')),
	abilities('ability.rs', 'is_unsuppressable_ability', 'disguise', 'flags.cantsuppress', flag('cantsuppress'),
		// Pokemon#ignoringAbility spares the gas holder by name (sim/pokemon.ts:888).
		{ allow: a => a.id === 'neutralizinggas' }),
	abilities(B, 'ps_cantsuppress', 'disguise', 'flags.cantsuppress', flag('cantsuppress')),
	abilities(B, 'ps_noentrain', 'disguise', 'flags.noentrain', flag('noentrain')),
	abilities(B, 'ps_noentrain', 'disguise', 'flags.noreceiver', flag('noreceiver')),
	abilities(B, 'ability_fails_skill_swap', 'disguise', 'flags.failskillswap', flag('failskillswap')),
	abilities(B, 'resolve_status_move_inner', 'imposter', 'flags.failroleplay without failskillswap', a => a.flags.failroleplay && !a.flags.failskillswap),
	abilities('pokemon.rs', 'ability_ignored_transformed', 'disguise', 'flags.notransform', flag('notransform')),
	abilities(B, 'weather_suppressed', 'cloudnine', 'suppressWeather', a => a.suppressWeather),
	abilities('ps_custom_rules.rs', 'TRAPPERS', 'shadowtag', 'onFoeTrapPokemon', a => a.onFoeTrapPokemon),
	// Items.
	items('pokemon.rs', 'compute_effective_item_id', 'machobrace', 'ignoreKlutz', i => i.ignoreKlutz),
	items(B, 'legal_choices_into', 'choiceband', 'isChoice', i => i.isChoice),
	items('item.rs', 'NO_ON_EAT', 'tamatoberry', 'a berry with onEat false', i => i.isBerry && !i.onEat),
];
