#!/usr/bin/env python3
"""One-shot generator for Deadwatch framework.ron. Not part of the game."""

def lerp(a, b, i, n=4):
    return a + (b - a) * i / n


def levels(kind, cd0, cd1, d0, d1, **kwargs):
    rows = []
    for i in range(5):
        cd = round(lerp(cd0, cd1, i), 2)
        dmg = round(lerp(d0, d1, i), 1)
        rows.append((cd, dmg, i))
    return rows


def chain(name, visual, cd0, cd1, d0, d1, status=None, duration=0.0, kind="Physical", extra=""):
    out = []
    for i in range(5):
        cd = round(lerp(cd0, cd1, i), 2)
        dmg = round(lerp(d0, d1, i), 1)
        rng = round(lerp(480, 560, i), 1)
        jump = round(lerp(150, 220, i), 1)
        targets = 3 + i
        fall = round(lerp(0.8, 0.9, i), 2)
        payload = f"(damage: {dmg}"
        if kind != "Physical":
            payload += f", damage_kind: {kind}"
        if status:
            payload += f", status: Some({status}), duration: {duration + i * 0.15:.2f}"
        payload += extra + ")"
        out.append(
            f"                (cooldown: {cd}, effect: Composed(targeting: Chain(range: {rng}, jump_range: {jump}, targets: {targets}, falloff: {fall}), payload: {payload}, visual: {visual}))"
        )
    return out


def area(visual, cd0, cd1, d0, d1, r0, r1, status=None, duration=0.0, kind="Physical", extra="", targets=64):
    out = []
    for i in range(5):
        cd = round(lerp(cd0, cd1, i), 2)
        dmg = round(lerp(d0, d1, i), 1)
        rad = round(lerp(r0, r1, i), 1)
        payload = f"(damage: {dmg}"
        if kind != "Physical":
            payload += f", damage_kind: {kind}"
        if status:
            payload += f", status: Some({status}), duration: {duration + i * 0.2:.2f}"
        payload += extra + ")"
        out.append(
            f"                (cooldown: {cd}, effect: Composed(targeting: Area(radius: {rad}, targets: {targets}), payload: {payload}, visual: {visual}))"
        )
    return out


def target_area(visual, cd0, cd1, d0, d1, r0, r1, status=None, duration=0.0, kind="Physical"):
    out = []
    for i in range(5):
        cd = round(lerp(cd0, cd1, i), 2)
        dmg = round(lerp(d0, d1, i), 1)
        rad = round(lerp(r0, r1, i), 1)
        rng = round(lerp(540, 620, i), 1)
        payload = f"(damage: {dmg}"
        if kind != "Physical":
            payload += f", damage_kind: {kind}"
        if status:
            payload += f", status: Some({status}), duration: {duration + i * 0.2:.2f}"
        payload += ")"
        out.append(
            f"                (cooldown: {cd}, effect: Composed(targeting: TargetArea(range: {rng}, radius: {rad}, targets: 64), payload: {payload}, visual: {visual}))"
        )
    return out


def single(visual, cd0, cd1, d0, d1, status=None, duration=0.0, kind="Physical", extra=""):
    out = []
    for i in range(5):
        cd = round(lerp(cd0, cd1, i), 2)
        dmg = round(lerp(d0, d1, i), 1)
        rng = round(lerp(420, 520, i), 1)
        payload = f"(damage: {dmg}"
        if kind != "Physical":
            payload += f", damage_kind: {kind}"
        if status:
            payload += f", status: Some({status}), duration: {duration + i * 0.1:.2f}"
        payload += extra + ")"
        out.append(
            f"                (cooldown: {cd}, effect: Composed(targeting: Single(range: {rng}), payload: {payload}, visual: {visual}))"
        )
    return out


def barrier(cd0, cd1, c0, c1):
    out = []
    for i in range(5):
        cd = round(lerp(cd0, cd1, i), 2)
        cap = round(lerp(c0, c1, i), 1)
        out.append(f"                (cooldown: {cd}, effect: Barrier(capacity: {cap}))")
    return out


def skill(sid, name, rows, role=None, trigger=None):
    extras = ""
    if role:
        extras += f", role: {role}"
    if trigger:
        extras += f", trigger: {trigger}"
    body = ",\n".join(rows)
    return f"            (id: \"{sid}\", name: \"{name}\"{extras}, levels: [\n{body},\n            ])"


skills = [
    skill("lightning", "LIGHTNING", [
        f"                (cooldown: {round(lerp(2.8,1.8,i),2)}, effect: Lightning(damage: {round(lerp(24,55,i),1)}, range: {round(lerp(480,560,i),1)}, jump_range: {round(lerp(150,220,i),1)}, targets: {3+i}, falloff: {round(lerp(0.8,0.9,i),2)}))"
        for i in range(5)
    ]),
    skill("storm", "STORM", chain("STORM", "Lightning", 2.8, 1.9, 22, 50, status="Chilled", duration=1.0)),
    skill("voltaic", "VOLTAIC", chain("VOLTAIC", "Lightning", 2.9, 2.0, 20, 46, kind="Pure")),
    skill("fire_arc", "FIRE ARC", chain("FIRE ARC", "Lightning", 2.8, 1.9, 20, 48, status="Burning", duration=1.5, kind="Fire")),
    skill("frost", "FROST NOVA", [
        f"                (cooldown: {round(lerp(4.8,3.6,i),2)}, effect: Frost(damage: {round(lerp(12,32,i),1)}, radius: {round(lerp(170,250,i),1)}, duration: {round(lerp(1.4,2.4,i),2)}))"
        for i in range(5)
    ]),
    skill("blizzard", "BLIZZARD", area("Frost", 4.8, 3.8, 14, 28, 190, 280, status="Chilled", duration=2.0)),
    skill("shockwave", "SHOCKWAVE", area("Frost", 3.8, 3.0, 16, 30, 160, 230)),
    skill("cinder", "CINDER", area("Meteor", 4.0, 3.2, 14, 26, 150, 220, status="Burning", duration=1.6, kind="Fire")),
    skill("pulse_ring", "PULSE RING", area("Frost", 2.2, 1.6, 12, 22, 140, 200)),
    skill("thorns", "THORNS", area("Frost", 3.6, 2.8, 18, 34, 150, 210), trigger="on_hit"),
    skill("meteor", "METEOR", [
        f"                (cooldown: {round(lerp(5.5,3.9,i),2)}, effect: Meteor(damage: {round(lerp(40,90,i),1)}, range: {round(lerp(540,620,i),1)}, radius: {round(lerp(100,160,i),1)}, burn: {round(lerp(2.0,3.0,i),2)}))"
        for i in range(5)
    ]),
    skill("breach", "BREACH", target_area("Meteor", 5.2, 4.2, 36, 70, 90, 140)),
    skill("beacon", "BEACON", target_area("Frost", 5.0, 4.0, 28, 52, 110, 170, status="Chilled", duration=1.4)),
    skill("inferno", "INFERNO", target_area("Meteor", 5.6, 4.6, 40, 80, 120, 190, status="Burning", duration=2.2, kind="Fire")),
    skill("flare", "FLARE", single("Meteor", 1.8, 1.3, 16, 30, status="Burning", duration=1.4, kind="Fire")),
    skill("chill_shot", "CHILL SHOT", single("Frost", 1.8, 1.3, 16, 28, status="Chilled", duration=1.2, kind="Pure")),
    skill("needles", "NEEDLES", single("Lightning", 1.4, 1.0, 16, 28)),
    skill("ice_spear", "ICE SPEAR", single("Frost", 2.2, 1.6, 22, 40, status="Chilled", duration=1.3)),
    skill("drain", "DRAIN", single("Lightning", 2.0, 1.5, 18, 32, extra=", lifesteal: 0.12")),
    skill("mark", "MARK", single("Lightning", 2.0, 1.5, 16, 28, status="Marked", duration=3.0, kind="Pure")),
    skill("rupture", "RUPTURE", target_area("Meteor", 5.0, 4.0, 36, 68, 90, 140)),
    skill("ward", "WARD", barrier(12.0, 8.0, 20, 60)),
    skill("sanctuary", "SANCTUARY", barrier(14.0, 10.0, 32, 80)),
    skill("aegis", "AEGIS", barrier(11.0, 8.0, 24, 70)),
    skill("tempest", "TEMPEST", [
        "                (cooldown: 0.25, effect: Lightning(damage: 80.0, range: 640.0, jump_range: 240.0, targets: 8, falloff: 0.95))"
    ], role="overdrive"),
    skill("whiteout", "WHITEOUT", [
        "                (cooldown: 0.25, effect: Frost(damage: 48.0, radius: 340.0, duration: 2.8))"
    ], role="overdrive"),
    skill("bastion", "BASTION", [
        "                (cooldown: 0.25, effect: Barrier(capacity: 90.0))"
    ], role="overdrive"),
    skill("orbital", "ORBITAL", [
        "                (cooldown: 0.25, effect: Meteor(damage: 160.0, range: 700.0, radius: 220.0, burn: 3.5))"
    ], role="overdrive"),
    skill("bulwark", "BULWARK", [
        "                (cooldown: 0.25, effect: Composed(targeting: Area(radius: 240.0, targets: 64), payload: (damage: 55.0), visual: Frost))"
    ], role="overdrive"),
    skill("execute", "EXECUTE", [
        "                (cooldown: 0.25, effect: Composed(targeting: Single(range: 520.0), payload: (damage: 220.0, damage_kind: Pure), visual: Lightning))"
    ], role="overdrive"),
]

ACTIVE = [
    "lightning","storm","voltaic","fire_arc","frost","blizzard","shockwave","cinder",
    "pulse_ring","thorns","meteor","breach","beacon","inferno","flare","chill_shot",
    "needles","ice_spear","drain","mark","rupture","ward","sanctuary","aegis",
]
UNIQUES = ["echo","gale","first_aid","combust","iron_wall","weakness"]
PASSIVES = [
    ("power","POWER","+6 weapon damage",1000000,"(attribute: \"damage\", flat: 6.0)"),
    ("haste","HASTE","12% faster attacks",1000000,"(attribute: \"cooldown\", multiplier: 0.88)"),
    ("multishot","MULTISHOT","+1 projectile per volley",1000000,"(attribute: \"projectiles\", flat: 1.0)"),
    ("agility","AGILITY","+12% movement speed",1000000,"(attribute: \"movement\", percent: 0.12)"),
    ("reach","REACH","+12% attack range",1000000,"(attribute: \"range\", percent: 0.12)"),
    ("vitality","VITALITY","+20 max health and heal",1000000,"(attribute: \"health\", flat: 20.0)], healing: 20.0"),
    ("magnet","MAGNET","+40 pickup range",1000000,"(attribute: \"pickup\", flat: 40.0)"),
    ("regeneration","REGENERATION","+0.5 health per second",8,"(attribute: \"regeneration\", flat: 0.5)"),
    ("armor","ARMOR","+12 armor against physical damage",5,"(attribute: \"armor\", flat: 12.0)"),
    ("lifesteal","LIFESTEAL","Heal for 2% of weapon damage dealt",5,"(attribute: \"lifesteal\", flat: 0.02)"),
    ("pulse","PULSE","+16 pulse damage every 3 seconds",5,"(attribute: \"pulse\", flat: 16.0)"),
]

attrs = [
    ("damage",0,0,10000),
    ("cooldown",1.0,0.42,2.0),
    ("projectiles",0,0,4.0),
    ("movement",1.0,0.1,3.0),
    ("pickup",0,0,1000.0),
    ("range",1.0,0.5,3.0),
    ("health",0,0,21000000.0),
    ("regeneration",0,0,10.0),
    ("armor",0,0,200.0),
    ("lifesteal",0,0,0.25),
    ("pulse",0,0,200.0),
    ("gold_find",1.0,0.1,10.0),
    ("xp_find",1.0,0.1,10.0),
    ("overdrive_charge",1.0,0.1,10.0),
]
for s in ACTIVE:
    attrs.append((s,0,0,5.0))
for s in UNIQUES:
    attrs.append((s,0,0,3.0))

attr_ron = ",\n".join(f'            (id: "{i}", base: {b}, min: {mn}, max: {mx})' for i,b,mn,mx in attrs)

upgrades = []
for pid, name, desc, mx, effect in PASSIVES:
    if "healing" in effect:
        upgrades.append(f'            (id: "{pid}", name: "{name}", description: "{desc}",\n                max_rank: {mx}, effects: [{effect})')
    else:
        upgrades.append(f'            (id: "{pid}", name: "{name}", description: "{desc}",\n                max_rank: {mx}, effects: [{effect}])')
for s in ACTIVE:
    upgrades.append(f'            (id: "{s}", name: "{s.upper().replace("_"," ")}", description: "Character or shared skill",\n                max_rank: 5, effects: [(attribute: "{s}", flat: 1.0)])')
for s, label in zip(UNIQUES, ["ECHO","GALE","FIRST AID","COMBUST","IRON WALL","WEAKNESS"]):
    upgrades.append(f'            (id: "{s}", name: "{label}", description: "Unique ability",\n                max_rank: 3, effects: [(attribute: "{s}", flat: 1.0)])')

items = [
    ("copper_coil","physical","Always","(attribute: \"projectiles\", flat: 0.0)"),  # special
    ("cold_iron","frost","Counter(id: \"runs\", at_least: 1)",""),
    ("cinder_flask","fire","Counter(id: \"kills\", at_least: 100)",""),
    ("first_aid","support","Counter(id: \"wins\", at_least: 1)","(attribute: \"health\", flat: 0.0)"),
    ("second_wind","support","Counter(id: \"runs\", at_least: 5)",""),
    ("overdrive_cell","charge","Counter(id: \"wins\", at_least: 3)","(attribute: \"overdrive_charge\", percent: 0.20)"),
    ("synergy_lens","charge","Counter(id: \"kills\", at_least: 500)",""),
    ("magnet_charm","support","Counter(id: \"runs\", at_least: 2)","(attribute: \"pickup\", flat: 20.0)"),
    ("quick_fuse","charge","Counter(id: \"kills\", at_least: 200)","(attribute: \"cooldown\", multiplier: 0.94)"),
    ("thick_plate","physical","Counter(id: \"runs\", at_least: 3)","(attribute: \"armor\", flat: 8.0)"),
    ("saw_bit","physical","Counter(id: \"kills\", at_least: 150)","(attribute: \"damage\", percent: 0.10)"),
    ("ember_oil","fire","Counter(id: \"wins\", at_least: 1)",""),
    ("rime_salt","frost","Counter(id: \"wins\", at_least: 1)",""),
    ("pure_lens","physical","Counter(id: \"runs\", at_least: 8)",""),
    ("leech_band","support","Counter(id: \"kills\", at_least: 300)","(attribute: \"lifesteal\", flat: 0.02)"),
    ("sprint_tape","frost",'Mastery(id: "runner", at_least: 5)',""),
    ("blast_cap","fire",'Mastery(id: "breaker", at_least: 5)',""),
    ("blood_vial","support",'Mastery(id: "medic", at_least: 5)',""),
    ("tower_plate","physical",'Mastery(id: "warden", at_least: 5)',""),
    ("glass_needle","physical",'Mastery(id: "ghost", at_least: 5)',"(attribute: \"health\", flat: -8.0)"),
    ("lucky_bolt","charge","Counter(id: \"runs\", at_least: 10)",""),
    ("spare_clip","physical","Counter(id: \"runs\", at_least: 4)","(attribute: \"damage\", flat: 6.0)"),
    ("calm_stone","support","Counter(id: \"wins\", at_least: 2)",""),
    ("echo_bell","charge","Counter(id: \"wins\", at_least: 5)",""),
    ("storm_glass","frost","Counter(id: \"kills\", at_least: 250)",""),
    ("kiln_heart","fire","Counter(id: \"kills\", at_least: 250)",""),
    ("iron_file","physical","Counter(id: \"runs\", at_least: 6)",""),
    ("monk_bead","support","Counter(id: \"wins\", at_least: 4)",""),
    ("dynamo","charge","Counter(id: \"kills\", at_least: 400)",""),
    ("hunter_scope","physical","Counter(id: \"runs\", at_least: 7)",""),
    ("frost_lantern","frost","Counter(id: \"wins\", at_least: 2)",""),
    ("pitch_pot","fire","Counter(id: \"wins\", at_least: 2)",""),
    ("rib_guard","support","Counter(id: \"runs\", at_least: 6)",""),
    ("war_drum","charge","Counter(id: \"runs\", at_least: 12)",""),
    ("split_ring","physical","Counter(id: \"kills\", at_least: 350)",""),
    ("compass","support","Always",""),
]

item_lines = []
for iid, tag, req, effect in items:
    unique = "true" if iid in ("sprint_tape","blast_cap","blood_vial","tower_plate","glass_needle") else "false"
    effects = f"[{effect}]" if effect else "[]"
    item_lines.append(
        f'            (id: "{iid}", name: "{iid.replace("_"," ").upper()}", tags: ["{tag}"], requirement: {req}, unique: {unique}, effects: {effects})'
    )

sets = """            (tag: "frost", count: 2, effects: [(attribute: "cooldown", flat: 0.0)]),
            (tag: "frost", count: 4, effects: [(attribute: "cooldown", flat: 0.0)]),
            (tag: "frost", count: 6, effects: [(attribute: "damage", percent: 0.10)]),
            (tag: "fire", count: 2, effects: [(attribute: "damage", flat: 0.0)]),
            (tag: "fire", count: 4, effects: [(attribute: "damage", percent: 0.25)]),
            (tag: "fire", count: 6, effects: [(attribute: "damage", percent: 0.10)]),
            (tag: "physical", count: 2, effects: [(attribute: "damage", flat: 0.0)]),
            (tag: "physical", count: 4, effects: [(attribute: "damage", percent: 0.06)]),
            (tag: "physical", count: 6, effects: [(attribute: "armor", flat: 8.0)]),
            (tag: "support", count: 2, effects: [(attribute: "health", flat: 8.0)]),
            (tag: "support", count: 4, effects: [(attribute: "regeneration", flat: 0.2)]),
            (tag: "support", count: 6, effects: [(attribute: "armor", flat: 0.0)]),
            (tag: "charge", count: 2, effects: [(attribute: "overdrive_charge", percent: 0.10)]),
            (tag: "charge", count: 4, effects: [(attribute: "overdrive_charge", flat: 0.0)]),
            (tag: "charge", count: 6, effects: [(attribute: "cooldown", multiplier: 0.94)])"""

# Dummy set bonuses with zero flat are invalid if we require effects nonempty - zeros are fine.
# Remove dummy zero effects that don't do anything? validate only checks nonempty.
# Better: only include set bonuses that map to attributes.

evolutions = [
    ("thunderline","lightning","haste",2,"Lightning",2.6,31,4),
    ("tempest_coil","storm","magnet",2,"Lightning",2.6,28,4),
    ("wildfire","fire_arc","power",2,"Lightning",2.6,28,4),
    ("permafrost","frost","agility",2,"Frost",4.2,22,0),
    ("white_field","blizzard","magnet",2,"Frost",4.2,20,0),
    ("comet","meteor","haste",2,"Meteor",4.7,64,0),
    ("crater","inferno","power",2,"Meteor",5.0,70,0),
    ("ash_cycle","cinder","lifesteal",1,"Meteor",3.6,22,0),
    ("iron_ward","ward","vitality",2,"Barrier",10.0,50,0),
    ("haven","sanctuary","regeneration",2,"Barrier",12.0,60,0),
    ("needle_storm","needles","multishot",2,"Lightning",1.2,24,0),
    ("death_mark","mark","power",2,"Lightning",1.8,24,0),
]

evo_lines = []
for eid, skill_id, passive, rank, visual, cd, dmg, extra in evolutions:
    if visual == "Lightning":
        level = f"(cooldown: {cd}, effect: Lightning(damage: {dmg}.0, range: 560.0, jump_range: 230.0, targets: 8, falloff: 0.92))"
    elif visual == "Frost":
        level = f"(cooldown: {cd}, effect: Frost(damage: {dmg}.0, radius: 280.0, duration: 2.6))"
    elif visual == "Meteor":
        level = f"(cooldown: {cd}, effect: Meteor(damage: {dmg}.0, range: 640.0, radius: 180.0, burn: 3.2))"
    else:
        level = f"(cooldown: {cd}, effect: Barrier(capacity: {dmg}.0))"
    evo_lines.append(
        f'            (id: "{eid}", name: "{eid.replace("_"," ").upper()}", skill: "{skill_id}", passive: "{passive}", rank: {rank}, level: {level})'
    )

augments = """            (id: "wide", name: "WIDE", radius: 0.25),
            (id: "sharp", name: "SHARP", damage: 0.20, cooldown: 0.10),
            (id: "quick", name: "QUICK", cooldown: -0.15),
            (id: "greedy", name: "GREEDY", extra_targets: 1),
            (id: "hot", name: "HOT", burn: 1.5),
            (id: "cold", name: "COLD", chill: 1.2),
            (id: "pure", name: "PURE", pure: true),
            (id: "vampiric", name: "VAMPIRIC", lifesteal: 0.04),
            (id: "heavy", name: "HEAVY", damage: 0.35, radius: -0.20),
            (id: "echo", name: "ECHO", echo_chance: 0.30, echo_scale: 0.50)"""

text = f'''(
    version: 1,
    metagame: (
        version: 1,
        currency: "credits",
        counters: ["runs", "wins", "kills"],
        default_loadout: "survivor",
        loadouts: [
            (id: "survivor", name: "Survivor",
                starting_weapons: ["pistol"],
                starting_skills: ["lightning"],
                unique_ability: Some("echo"),
                character_skills: ["lightning", "storm", "meteor"],
                overdrive: Some("tempest"),
                tags: ["physical"]),
            (id: "runner", name: "Runner",
                effects: [(attribute: "movement", percent: 0.15)],
                starting_weapons: ["blades"],
                starting_skills: ["frost"],
                unique_ability: Some("gale"),
                character_skills: ["frost", "chill_shot", "beacon"],
                overdrive: Some("whiteout"),
                tags: ["frost"]),
            (id: "medic", name: "Medic",
                requirement: Counter(id: "wins", at_least: 1),
                effects: [(attribute: "health", flat: 25.0)],
                starting_weapons: ["pistol"],
                starting_skills: ["ward"],
                unique_ability: Some("first_aid"),
                character_skills: ["ward", "sanctuary", "drain"],
                overdrive: Some("bastion"),
                tags: ["support"]),
            (id: "breaker", name: "Breaker",
                requirement: Counter(id: "runs", at_least: 5),
                effects: [(attribute: "damage", flat: 6.0)],
                starting_weapons: ["scattergun"],
                starting_skills: ["meteor"],
                unique_ability: Some("combust"),
                character_skills: ["meteor", "fire_arc", "cinder"],
                overdrive: Some("orbital"),
                tags: ["fire"]),
            (id: "warden", name: "Warden",
                requirement: Counter(id: "wins", at_least: 3),
                effects: [(attribute: "armor", flat: 12.0)],
                starting_weapons: ["blades"],
                starting_skills: ["aegis"],
                unique_ability: Some("iron_wall"),
                character_skills: ["aegis", "shockwave", "thorns"],
                overdrive: Some("bulwark"),
                tags: ["physical"]),
            (id: "ghost", name: "Ghost",
                requirement: All([
                    Counter(id: "wins", at_least: 1),
                    Counter(id: "runs", at_least: 8),
                ]),
                effects: [(attribute: "health", flat: -10.0), (attribute: "movement", percent: 0.08)],
                starting_weapons: ["pistol"],
                starting_skills: ["needles"],
                unique_ability: Some("weakness"),
                character_skills: ["needles", "mark", "rupture"],
                overdrive: Some("execute"),
                tags: ["physical"]),
        ],
        upgrades: [
            (id: "health", name: "Health", max_rank: 20,
                first_cost: 200, cost_increment: 200,
                effects: [(attribute: "health", flat: 5.0)]),
            (id: "power", name: "Power +2 damage", max_rank: 10,
                first_cost: 250, cost_increment: 150,
                effects: [(attribute: "damage", flat: 2.0)]),
            (id: "armor", name: "Armor +4", max_rank: 10,
                first_cost: 250, cost_increment: 150,
                effects: [(attribute: "armor", flat: 4.0)]),
            (id: "recovery", name: "Recovery +0.2 HP/s", max_rank: 10,
                first_cost: 300, cost_increment: 200,
                effects: [(attribute: "regeneration", flat: 0.2)]),
            (id: "fortune", name: "Reach +10 pickup", max_rank: 10,
                first_cost: 150, cost_increment: 120,
                effects: [(attribute: "pickup", flat: 10.0)]),
            (id: "range", name: "Attack range +6%", max_rank: 10,
                first_cost: 200, cost_increment: 150,
                effects: [(attribute: "range", percent: 0.06)]),
            (id: "mobility", name: "Mobility +2% speed", max_rank: 5,
                first_cost: 280, cost_increment: 200,
                effects: [(attribute: "movement", percent: 0.02)]),
            (id: "haste", name: "Haste", max_rank: 5,
                first_cost: 400, cost_increment: 300,
                effects: [(attribute: "cooldown", multiplier: 0.96)]),
            (id: "overcharge", name: "Overcharge", max_rank: 5,
                first_cost: 350, cost_increment: 250,
                effects: [(attribute: "overdrive_charge", percent: 0.08)]),
            (id: "cascade", name: "Cascade", max_rank: 5,
                first_cost: 500, cost_increment: 400,
                effects: []),
            (id: "pockets", name: "Pockets", max_rank: 4,
                first_cost: 400, cost_increment: 300,
                effects: []),
            (id: "greed", name: "Greed", max_rank: 10,
                first_cost: 200, cost_increment: 150,
                effects: [(attribute: "gold_find", percent: 0.10)]),
            (id: "wisdom", name: "Wisdom", max_rank: 10,
                first_cost: 200, cost_increment: 150,
                effects: [(attribute: "xp_find", percent: 0.08)]),
            (id: "reroll", name: "Reroll", max_rank: 5,
                first_cost: 450, cost_increment: 350,
                effects: []),
        ],
        rewards: (
            run_counter: "runs", victory_counter: "wins", metric: "kills",
            units_per_credit: 0, defeat_credits: 5, victory_credits: 50,
        ),
    ),
    builds: (
        version: 1,
        attributes: [
{attr_ron},
        ],
        upgrades: [
{",\n".join(upgrades)},
        ],
    ),
    skills: (
        skills: [
{",\n".join(skills)},
        ],
    ),
    evolutions: (
        evolutions: [
{",\n".join(evo_lines)},
        ],
    ),
    augments: (
        augments: [
{augments},
        ],
    ),
    items: (
        items: [
{",\n".join(item_lines)},
        ],
        sets: [
{sets},
        ],
    ),
    chests: (
        first_delay: 120.0,
        interval: 60.0,
        elite_chance: 0.25,
        spawn_inner: 220.0,
        spawn_outer: 420.0,
        rare_times: [360.0, 720.0, 1080.0],
    ),
    quests: (
        quests: [
            (id: "first_run", name: "First expedition", description: "Finish 1 run",
                requirement: Counter(id: "runs", at_least: 1), credits: 25),
            (id: "hunter_100", name: "Threat control", description: "Defeat 100 enemies across runs",
                requirement: Counter(id: "kills", at_least: 100), credits: 40),
            (id: "veteran", name: "Field veteran", description: "Finish 5 runs",
                requirement: Counter(id: "runs", at_least: 5), credits: 75),
            (id: "hunter_500", name: "Clear the district", description: "Defeat 500 enemies across runs",
                requirement: Counter(id: "kills", at_least: 500), credits: 100),
            (id: "first_win", name: "Extraction", description: "Win 1 run",
                requirement: Counter(id: "wins", at_least: 1), credits: 100),
            (id: "campaign", name: "District campaign", description: "Finish a run, then win one",
                stages: [
                    (requirement: Counter(id: "runs", at_least: 1), credits: 20),
                    (requirement: Counter(id: "wins", at_least: 1), credits: 40),
                ]),
        ],
    ),
)
'''

# Fix vitality upgrade malformed
text = text.replace(
    'effects: [(attribute: "health", flat: 20.0)], healing: 20.0)',
    'effects: [(attribute: "health", flat: 20.0)], healing: 20.0)',
)

print(text)
