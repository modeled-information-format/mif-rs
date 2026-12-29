#!/usr/bin/env python3
"""Writes fixtures/proving/corpus: the invented Skerrow Island Ferries vault.

    python3 fixtures/proving/build.py

Standard library only. The same script writes the same bytes: every choice is
a hash of its name, never a random number. Edit this script, not the corpus.
"""

import hashlib
import json
import pathlib
import posixpath
import shutil
import uuid
from datetime import date, timedelta

ROOT = pathlib.Path(__file__).resolve().parent / "corpus"
NOW = date(2026, 6, 1)
DOCS = {}


def pick(key, options):
    """One of `options`, always the same for `key`."""
    n = int.from_bytes(hashlib.sha256(key.encode()).digest()[:8], "big")
    return options[n % len(options)]


def number(key, low, high):
    return pick(key, range(low, high + 1))


def day(text):
    return date.fromisoformat(text)


def stamp(when):
    return f"{when.isoformat()}T00:00:00Z"


def words(when):
    return f"{when.day} {when:%B %Y}"


def slug(title):
    return title.lower().replace("'", "").replace(" ", "-")


class Doc:
    def __init__(self, folder, title, kind, summary, body, base="semantic", start=None,
                 until=None, recorded=None, ttl=None, decay=None, status="active",
                 trust="moderate_confidence"):
        self.path = f"{folder}/{slug(title)}.md"
        self.folder, self.title, self.kind = folder, title, kind
        self.summary, self.body, self.base = summary, body, base
        self.start = start or day("2020-01-06")
        self.until, self.ttl, self.decay = until, ttl, decay
        self.recorded = recorded or self.start
        self.status, self.trust = status, trust
        self.edges = []
        assert self.path not in DOCS, self.path
        DOCS[self.path] = self

    def link(self, kind, target, start=None, until=None):
        self.edges.append((kind, target, start, until))

    def relative(self, target):
        """Half the links are root-relative and half relative to the file."""
        path = target.path if isinstance(target, Doc) else target
        if pick(self.path + path, [True, False]):
            return "/" + path
        return posixpath.relpath(path, self.folder)

    def render(self):
        q = json.dumps
        out = ["---", f"id: {q(str(uuid.uuid5(uuid.NAMESPACE_URL, 'skerrow/' + self.path)))}",
               f"type: {q(self.base)}", f"created: {q(stamp(self.recorded))}",
               f"modified: {q(stamp(self.recorded))}", f"namespace: {q(self.folder)}",
               f"title: {q(self.title)}", f"summary: {q(self.summary)}",
               "tags:", f"  - {q(self.kind)}", "temporal:", '  "@type": "TemporalMetadata"',
               f"  validFrom: {q(stamp(self.start))}"]
        if self.until:
            out.append(f"  validUntil: {q(stamp(self.until))}")
        out.append(f"  recordedAt: {q(stamp(self.recorded))}")
        if self.ttl:
            out.append(f"  ttl: {q(self.ttl)}")
        if self.decay:
            out += ["  decay:", f"    model: {q(self.decay)}"]
            if self.decay == "exponential":
                out.append('    halfLife: "P180D"')
        confidence = {"high_confidence": 0.95, "moderate_confidence": 0.8, "low_confidence": 0.5}
        out += ["provenance:", '  "@type": "Provenance"', '  sourceType: "user_explicit"',
                f"  trustLevel: {q(self.trust)}", f"  confidence: {confidence[self.trust]}"]
        if self.edges:
            out.append("relationships:")
        for kind, target, start, until in self.edges:
            out += [f"  - type: {q(kind)}", f"    target: {q(self.relative(target))}"]
            if start or until:
                out.append("    metadata:")
            if start:
                out.append(f"      validFrom: {q(stamp(start))}")
            if until:
                out.append(f"      validUntil: {q(stamp(until))}")
        out += ["ontology:", '  "@type": "OntologyReference"', '  id: "skerrow-ferries"',
                '  version: "0.1.0"', "entity:", f"  name: {q(self.title)}",
                f"  entity_type: {q(self.kind)}", f"  status: {q(self.status)}", "---", "",
                f"# {self.title}", "", self.body]
        if self.edges:
            out += ["", "## Relationships", ""]
        for kind, target, start, until in self.edges:
            title = target.title if isinstance(target, Doc) else "a record no longer held"
            out.append(f"- {kind} [{title}]({self.relative(target)}){period(start, until)}")
        return "\n".join(out) + "\n"


def period(start, until):
    if start and until:
        return f" from {start.isoformat()} until {until.isoformat()}"
    if start:
        return f" since {start.isoformat()}"
    return f" until {until.isoformat()}" if until else ""


def history(key, targets, first, changes):
    """`changes` + 1 back-to-back periods from `first`, never repeating a
    target twice running: [(target, start, until or None)]."""
    span = (NOW - timedelta(days=60) - first).days // (changes + 1)
    starts = [first]
    for n in range(1, changes + 1):
        starts.append(first + timedelta(days=span * n + number(f"{key}/{n}", -40, 40)))
    chosen = []
    for n in range(changes + 1):
        left = [t for t in targets if not chosen or t is not chosen[-1]]
        chosen.append(pick(f"{key}/target/{n}", left))
    return list(zip(chosen, starts, starts[1:] + [None]))


def assign(doc, kind, targets, changes, first="2021-03-01"):
    periods = history(f"{doc.title}/{kind}", targets, day(first), changes)
    for target, start, until in periods:
        doc.link(kind, target, start, until)
    return periods


# ---- Teams, suppliers, harbours, berths ------------------------------------

TEAMS = {
    "Lantern Watch": ("night harbour patrols", "fourteen", "walks every quay twice between dusk and dawn"),
    "Copper Bench": ("engine overhauls", "nine", "strips and rebuilds main engines in the long shed"),
    "Tidewrights": ("hull and deck repairs", "eleven", "keeps the slipway and the timber store"),
    "Signal House": ("radio and navigation", "six", "answers every distress call first"),
    "Rope Loft": ("moorings and lifting gear", "eight", "splices, tests, and retires every line"),
    "Harbour Desk": ("berth bookings", "five", "settles who lies where when the weather turns"),
    "Gangway Crew": ("passenger boarding", "sixteen", "counts everyone on and everyone off"),
    "Ledger Room": ("fares and accounts", "seven", "closes the books on the third of each month"),
    "Grey Coats": ("safety inspections", "four", "can stop a sailing without asking anyone"),
    "Training Yard": ("courses and drills", "six", "runs the mock bridge and the cold-water tank"),
    "Saltmarsh Gang": ("dredging and buoys", "ten", "works the channel at low water"),
    "Weather Bench": ("forecasts and delays", "three", "issues the go or no-go at five each morning"),
}
teams = {}
for title, (duty, size, habit) in TEAMS.items():
    teams[title] = Doc("_shared/teams", title, "team", f"The team of {size} responsible for {duty}.",
                       f"{title} has {size} members and is responsible for {duty}. It {habit}.\n\n"
                       f"New members shadow the team for {number(title, 3, 9)} weeks before they work alone.",
                       trust="high_confidence")
team = list(teams.values())

SUPPLIERS = {
    "Ostrel Marine": ("pumps and valves", "Ostrel"), "Fennick and Daughter": ("switchgear", "Port Fennick"),
    "Quillon Optics": ("lamps and lenses", "Marrowgate"), "Brackwater Forge": ("castings and chain", "Brackwater"),
    "Vantry Instruments": ("gauges and sensors", "Vantry"), "Holm Rigging Works": ("wire and winches", "Holm"),
    "Pellow Electric": ("batteries and chargers", "Pellow Cross"), "Dunmarrow Glass": ("bridge windows", "Dunmarrow"),
    "Iselin Radio": ("transmitters", "Iselin"), "Corran Hydraulics": ("rams and hoses", "Corran Mills"),
}
suppliers = []
for title, (goods, town) in SUPPLIERS.items():
    suppliers.append(Doc("board/suppliers", title, "supplier", f"A maker of {goods} in {town}.",
                         f"{title} makes {goods} at its works in {town}. Orders take "
                         f"{number(title, 2, 14)} weeks, and the company gives a "
                         f"{number(title + 'w', 12, 48)}-month warranty.\n\n"
                         f"{pick(title, ['It answers the telephone on Sundays.', 'Its invoices arrive late and correct.', 'It will not ship in January.', 'It keeps drawings of everything it has sold.'])}"))

HARBOURS = {
    "Skerrow Haven": "the main island's deep harbour, open in any wind but a north-easterly",
    "Port Aldry": "the mainland terminal, with the railhead and the fuel store",
    "Little Cantle": "a drying harbour used for two hours either side of high water",
    "Marl Bay": "a sandy bay with one long pier and no shelter from the west",
    "Eastering": "a fishing harbour that shares its quay with the ferries",
    "Tolver Sound": "a narrow sound where the tide runs at five knots",
    "North Wick": "the northernmost landing, iced over in most Februaries",
    "Penhallan Quay": "a stone quay below the old lighthouse",
}
harbours = []
for title, what in HARBOURS.items():
    doc = Doc("operations/harbours", title, "harbour", f"{title} is {what}.",
              f"{title} is {what}. The depth at the entrance is {number(title, 3, 12)}.{number(title + 'd', 1, 9)} "
              f"metres at the lowest tide, and a single light marks the channel.\n\nFreight is "
              f"{pick(title, ['landed before eight in the morning', 'landed after the last passenger sailing', 'not handled here', 'handled on Tuesdays and Fridays'])}.")
    assign(doc, "ferry:managed-by", team, number(title + "m", 2, 3))
    harbours.append(doc)

BERTHS = ["Anvil Berth", "Bollard Nine", "Cinder Stage", "Deepwater Arm", "Eel Steps", "Fender Row",
          "Gannet Stage", "Hollow Quay", "Ice House Berth", "Jetty Four", "Kelp Wall", "Long Pier Head",
          "Mussel Slip", "Net Loft Berth"]
berths = []
for n, title in enumerate(BERTHS):
    length = number(title, 28, 96)
    doc = Doc("operations/berths", title, "berth", f"A {length}-metre berth in {harbours[n % 8].title}.",
              f"{title} is {length} metres long and takes vessels drawing up to "
              f"{number(title + 'd', 2, 6)} metres. "
              f"{pick(title, ['The ladder is on the seaward side.', 'Shore power is fitted.', 'The fendering was renewed with old tyres.', 'It floods at the highest spring tides.'])}")
    doc.link("part-of", harbours[n % 8])
    berths.append(doc)

# ---- Vessels, certificates, systems, routes --------------------------------

VESSELS = ["Amber Wren", "Barley Moon", "Cold Harbour Lass", "Dunlin", "Evening Primrose", "Fathom Five",
           "Grey Mullet", "Hesper", "Island Courier", "Juniper Tide", "Kittiwake Rose", "Lodestar",
           "Merry Dancer", "Northern Pearl", "Old Faithful", "Petrel", "Quicksilver", "Razorbill"]
workshops = [teams[t] for t in ("Copper Bench", "Tidewrights", "Rope Loft", "Signal House", "Saltmarsh Gang")]
vessels = []
for title in VESSELS:
    seats, built = number(title, 40, 420), number(title + "b", 1968, 2018)
    what = pick(title + "k", ["passenger ferry", "car ferry", "freight and passenger ferry", "fast catamaran"])
    doc = Doc("operations/vessels", title, "vessel", f"A {what} for {seats} people, built in {built}.",
              f"{title} is a {what} built in {built}. She carries {seats} people at "
              f"{number(title + 's', 9, 31)} knots and burns {number(title + 'f', 60, 390)} litres of fuel an hour.\n\n"
              f"{pick(title + 'q', ['She rolls in a beam sea and is kept off the western runs in winter.', 'Her bow door sticks in hard frost.', 'Her wheelhouse was raised by a metre to see over the freight deck.', 'She steers poorly astern.', 'Her engines came from a lifeboat.'])}")
    assign(doc, "ferry:berthed-at", berths, number(title + "c", 2, 3))
    assign(doc, "ferry:maintained-by", workshops, number(title + "m", 1, 3))
    # One certificate a year; each lapses when the next begins.
    month = number(title + "month", 1, 5)
    for year in range(2022, 2027):
        start = date(year, month, 1)
        until = date(year + 1, month, 1)
        limit = seats - number(f"{title}{year}", 0, 30)
        certificate = Doc("operations/certificates", f"{title} Safety Certificate {year}", "certificate",
                          f"{title} may carry {limit} people until {words(until)}.",
                          f"The examiner found {title} fit for service on {words(start)}. She may carry {limit} "
                          f"people. {pick(f'{title}{year}x', ['Two life rafts were replaced.', 'A fire door was rehung.', 'The emergency lighting was renewed.', 'No defects were found.', 'One bilge alarm failed and was repaired the same day.'])}",
                          base="episodic", start=start, until=until,
                          status="active" if until > NOW else "retired", trust="high_confidence")
        doc.link("ferry:certified-by", certificate)
    vessels.append(doc)

SYSTEMS = {
    "Foghorn Array": "sounds in thick weather", "Ballast Pump Set": "moves water between the trim tanks",
    "Harbour Radar": "tracks every vessel within six miles", "Ticket Gate": "reads tickets at the quay",
    "Tide Gauge Network": "reports the water level each minute", "Link Span Ram": "raises the car ramp",
    "Mooring Winch": "holds a vessel against the quay", "Deck Floodlights": "light the freight deck",
    "Bilge Alarm": "warns of water below the engine room", "Shore Power Cabinet": "feeds berthed vessels",
    "Rescue Davit": "lowers the rescue boat", "Passenger Counter": "counts people over the gangway",
    "Fuel Meter": "measures fuel at the hose", "Weather Mast": "measures wind at the pier head",
    "Radio Relay": "carries calls past the headland", "Slipway Cradle": "carries hulls up the slip",
    "Engine Hour Logger": "records running hours", "Anchor Windlass": "raises the anchor",
    "Bow Door Sensor": "shows whether the bow door is shut", "Cold Store Compressor": "chills the fish store",
    "Channel Buoy Lamp": "marks the channel at night", "Evacuation Slide": "empties a full deck in minutes",
    "Baggage Hoist": "lifts luggage to the upper deck", "Waiting Room Heater": "warms the terminal",
    "Public Address Loop": "carries announcements", "Dredge Pump": "clears silt from the berths",
}
systems = []
for title, what in SYSTEMS.items():
    doc = Doc("operations/systems", title, "system", f"The equipment that {what}.",
              f"The {title} {what}. It is tested every {number(title, 2, 26)} weeks and draws "
              f"{number(title + 'a', 3, 60)} amps.\n\n"
              f"{pick(title + 'f', ['Salt in the connectors causes most of its faults.', 'A spare is kept at the terminal.', 'It fails safe.', 'It must be isolated before anyone opens the cover.'])}")
    assign(doc, "ferry:supplied-by", suppliers, number(title + "c", 1, 3))
    systems.append(doc)

ROUTES = ["Aldry Direct", "Cantle Hopper", "Dawn Mail Run", "Eastering Link", "Freight Night Run",
          "Golden Sands Run", "High Summer Express", "Inner Sound Loop", "Lighthouse Circular",
          "Market Day Service", "Northern Round", "Outer Skerries Run", "School Boat", "Sunset Crossing",
          "Tolver Shuttle", "Winter Lifeline"]
routes = []
for title in ROUTES:
    minutes = number(title, 12, 165)
    ends = pick(title + "e", [(a, b) for a in harbours for b in harbours if a is not b])
    doc = Doc("operations/routes", title, "route",
              f"The {minutes}-minute sailing between {ends[0].title} and {ends[1].title}.",
              f"{title} takes {minutes} minutes and sails {number(title + 'n', 1, 12)} times a day. "
              f"{pick(title + 'q', ['It is the first service cancelled in a gale.', 'Islanders travel at half fare.', 'Dogs travel free.', 'It carries the post.', 'It loses money and is kept for the hospital.'])}\n\n"
              f"The vessel on this route has changed over the years; each period is listed below.")
    assign(doc, "ferry:served-by", vessels, 3 if number(title + "c", 0, 2) else 4)
    doc.link("ferry:departs-from", ends[0])
    routes.append(doc)

# ---- Minutes, incidents, decisions -----------------------------------------

minutes_docs = []
for n, (season, when) in enumerate([("Spring 2022", "2022-04-12"), ("Autumn 2022", "2022-10-11"),
                                    ("Spring 2023", "2023-04-18"), ("Autumn 2023", "2023-10-10"),
                                    ("Spring 2024", "2024-04-16"), ("Autumn 2024", "2024-10-15"),
                                    ("Spring 2025", "2025-04-15"), ("Autumn 2025", "2025-10-14"),
                                    ("Spring 2026", "2026-04-14")]):
    start = day(when)
    minutes_docs.append(Doc("board/minutes", f"{season} Board Minutes", "minutes",
                            f"The board met on {words(start)}.",
                            f"The board met on {words(start)} with {number(season, 6, 11)} members present. Passenger "
                            f"numbers were {pick(season, ['up', 'down', 'level'])} on the year before. The meeting closed at "
                            f"{pick(season + 't', ['half past eight', 'ten minutes to nine', 'a quarter past nine'])}.",
                            base="episodic", start=start))

EVENTS = {
    "Grounding": "touched the bottom at low water and floated off undamaged",
    "Engine Fire": "lost an engine to a small fire that the crew put out in four minutes",
    "Missed Sailing": "left forty passengers behind after a count went wrong",
    "Fouled Propeller": "picked up a drifting net and was towed in",
    "Gangway Slip": "was boarding when a passenger fell on the wet gangway",
    "Fog Delay": "waited three hours outside the harbour in fog",
    "Broken Line": "parted a stern line in a squall",
}
incidents = []
for n in range(42):
    vessel = vessels[n % 18] if n < 36 else vessels[number(f"extra{n}", 0, 17)]
    event = list(EVENTS)[(n * 3 + n // 18) % 7]
    when = day("2022-01-10") + timedelta(days=37 * n + number(f"incident{n}", 0, 20))
    title = f"{vessel.title} {event} {when:%B %Y}"
    doc = Doc("operations/incidents", title, "incident", f"{vessel.title} {EVENTS[event]}.",
              f"On {words(when)} {vessel.title} {EVENTS[event]}. "
              f"{pick(f'i{n}', ['Nobody was hurt.', 'One crew member was treated ashore.', 'The sailing was cancelled and fares were refunded.'])} "
              f"The report was closed after {number(f'i{n}d', 3, 40)} days.",
              base="episodic", start=when, recorded=when + timedelta(days=number(f"i{n}r", 0, 9)),
              ttl=pick(f"i{n}ttl", [None, None, "P2Y", "P3Y"]),
              decay=pick(f"i{n}decay", [None, "exponential", "linear", "step"]),
              trust=pick(f"i{n}t", ["low_confidence", "moderate_confidence", "high_confidence"]))
    doc.link("ferry:concerns", vessel)
    later = [m for m in minutes_docs if m.start > when]
    if later and n % 2:
        doc.link("mentioned-in", later[0])
    incidents.append(doc)

# ---- Policies and procedures, in dated versions ----------------------------

POLICIES = {
    "Life Jacket Policy": ("Every passenger under {n} years old wears a life jacket on deck.", 8, 16),
    "Gale Limit Policy": ("No sailing leaves in winds above {n} knots.", 30, 48),
    "Fare Refund Policy": ("A fare is refunded when a sailing is more than {n} minutes late.", 20, 90),
    "Crew Rest Policy": ("Crew rest for at least {n} hours between duties.", 8, 13),
    "Fuel Reserve Policy": ("A vessel sails with at least {n} percent of her fuel in reserve.", 15, 40),
    "Dangerous Goods Policy": ("No more than {n} litres of petrol travel on one sailing.", 50, 400),
    "Bicycle Carriage Policy": ("Each sailing carries at most {n} bicycles.", 6, 40),
    "Night Sailing Policy": ("Night sailings need {n} lookouts.", 2, 5),
    "Supplier Payment Policy": ("Suppliers are paid within {n} days.", 14, 60),
    "Lost Property Policy": ("Lost property is kept for {n} days.", 28, 180),
    "Fog Speed Policy": ("In fog a vessel makes no more than {n} knots.", 3, 9),
    "Hull Survey Policy": ("Hulls are surveyed every {n} months.", 12, 36),
    "Livestock Policy": ("Up to {n} sheep travel on a freight sailing.", 20, 120),
    "Radio Watch Policy": ("The radio is checked every {n} minutes.", 10, 60),
    "Boarding Count Policy": ("Passengers are counted {n} minutes before departure.", 3, 15),
    "Spare Parts Policy": ("Stores hold {n} weeks of spare parts.", 4, 26),
}


def versions(title, changes):
    """Version starts: the first in 2021, the last before NOW."""
    return [(start, until) for _, start, until in
            history(title, [object(), object()], date(2021, number(title, 1, 12), 1), changes)]


policies = []
for title, (rule, low, high) in POLICIES.items():
    family, used = [], set()
    for start, until in versions(title, 3):
        n = next(v for v in (number(f"{title}{start}{k}", low, high) for k in range(99)) if v not in used)
        used.add(n)
        name = f"{title} {start.year}" if f"{title} {start.year}" not in {d.title for d in family} \
            else f"{title} {start.year} Revision"
        doc = Doc("_shared/policies", name, "policy", rule.format(n=n),
                  f"{rule.format(n=n)} The rule applies from {words(start)}"
                  f"{' until ' + words(until) if until else ''}.\n\n"
                  f"{pick(name, ['Exceptions need a signature from the duty manager.', 'There are no exceptions.', 'The master may depart from it to save life.', 'Breaches are reported within a day.'])}",
                  start=start, until=until, recorded=start - timedelta(days=number(name + "r", 0, 45)),
                  status="superseded" if until else "active", trust="high_confidence")
        if family:
            doc.link("supersedes", family[-1])
        family.append(doc)
    assign(family[-1], "ferry:owned-by", team, 0)
    policies.append(family)

# A decision behind half the policy families' current versions, itself derived
# from an incident or recorded in minutes.
for n, family in enumerate(policies):
    current = family[-1]
    before = [i for i in incidents if i.start < current.start]
    when = current.start - timedelta(days=20)
    title = f"{current.title.rsplit(' ', 1)[0] if current.title[-1].isdigit() else current.title} Decision"
    doc = Doc("board/decisions", title, "decision", f"The board chose the limit in {current.title}.",
              f"On {words(when)} the board voted {number(title, 5, 9)} to {number(title + 'a', 0, 4)} for the new limit. "
              f"{pick(title, ['The old limit had been ignored for a year.', 'The insurers had asked for it.', 'Two masters spoke against it.', 'It was tried for a month first.'])}",
              base="episodic", start=when)
    current.link("derived-from", doc)
    if before:
        doc.link("derived-from", before[-1 - n % 3 if len(before) > 2 else -1])
    later = [m for m in minutes_docs if m.start >= when]
    if later:
        doc.link("mentioned-in", later[0])

PROCEDURES = {
    "Cold Start Procedure": "Warm the block for {n} minutes before turning the engine.",
    "Man Overboard Drill": "Turn toward the side the person fell and launch the boat within {n} seconds.",
    "Berthing in Cross Wind": "Approach at {n} degrees to the quay and let the wind set her down.",
    "Ramp Loading Order": "Load the heaviest {n} vehicles first, along the centre line.",
    "Fire Door Check": "Close every fire door and time it; {n} seconds is the limit.",
    "Life Raft Inspection": "Weigh each gas bottle and reject one more than {n} grams light.",
    "Fuel Transfer Procedure": "Stop and dip the tank after every {n} litres.",
    "Passenger Count Procedure": "Count twice; recount when the two differ by more than {n}.",
    "Anchor Watch Procedure": "Take a bearing every {n} minutes.",
    "Frozen Deck Procedure": "Spread {n} kilograms of grit before opening the gangway.",
    "Bilge Pumping Procedure": "Pump for {n} minutes, then look for oil before going on.",
    "Radio Silence Procedure": "Call on the second channel after {n} minutes without an answer.",
}
procedures = []
for k, (title, step) in enumerate(PROCEDURES.items()):
    family = []
    for v, (start, until) in enumerate(versions(title, 2), 1):
        name = f"{title} Issue {v}"
        n = number(title, 5, 30) + 7 * v
        doc = Doc("operations/procedures", name, "procedure", step.format(n=n),
                  f"1. Tell the bridge.\n2. {step.format(n=n)}\n3. "
                  f"{pick(name, ['Write the time in the log.', 'Report to the duty manager.', 'Sign the sheet by the door.'])}",
                  base="procedural", start=start, until=until, status="superseded" if until else "active")
        if family:
            doc.link("supersedes", family[-1])
        family.append(doc)
    current = family[-1]
    current.link("implements", policies[(k * 5) % 16][-1])
    current.link("uses", systems[(k * 7) % 26])
    procedures.append(family)
for a, b in [(2, 8), (4, 9), (0, 6)]:
    procedures[a][-1].link("conflicts-with", procedures[b][-1])
for a, b in [(1, 10), (3, 12)]:
    policies[a][-1].link("conflicts-with", policies[b][-1])

# ---- Courses and projects --------------------------------------------------

COURSES = ["Boat Handling Course", "Cold Water Survival Course", "Crowd Control Course", "Engine Room Course",
           "First Aid Course", "Lifting Gear Course", "Night Pilotage Course", "Radio Operator Course",
           "Ramp Marshal Course", "Rope Work Course", "Ship Stability Course", "Ticket Office Course"]
for n, title in enumerate(COURSES):
    doc = Doc("_shared/courses", title, "course",
              f"A {number(title, 1, 10)}-day course that ends in a practical test.",
              f"The {title} takes {number(title, 1, 10)} days for up to {number(title + 'p', 4, 18)} people. "
              f"The pass mark is {number(title + 'm', 60, 90)} percent, and a pass lasts "
              f"{number(title + 'y', 1, 5)} years.")
    doc.link("ferry:teaches", procedures[n][-1])
    assign(doc, "ferry:run-by", team, number(title + "c", 1, 3))

PROJECTS = ["Quay Lighting Project", "Electric Ferry Trial", "Paperless Tickets Project", "Sea Wall Repair",
            "Channel Deepening Project", "Terminal Roof Project", "Fleet Repainting Project", "Radar Renewal Project",
            "Island Freight Study", "Winter Timetable Review", "Heritage Vessel Appeal", "Fuel Saving Trial",
            "Accessible Boarding Project", "Seabird Survey"]
for n, title in enumerate(PROJECTS):
    doc = Doc("board/projects", title, "project", f"A project with a budget of {number(title, 12, 900)} thousand crowns.",
              f"The {title} has a budget of {number(title, 12, 900)} thousand crowns and "
              f"{pick(title, ['is ahead of its plan', 'is three months behind its plan', 'was paused for one winter', 'has spent half its money'])}. "
              f"It reports to the board {pick(title + 'r', ['monthly', 'each quarter', 'twice a year'])}.",
              start=day("2021-01-04"))
    assign(doc, "ferry:led-by", team, number(title + "c", 1, 3))
    doc.link("uses", systems[(n * 5 + 3) % 26])

# ---- What a reader must not trip over --------------------------------------

# Not yet in force at NOW: a question asked today must not be answered by it.
for title, n in [("Gale Limit Policy", 26), ("Crew Rest Policy", 14), ("Fog Speed Policy", 2)]:
    rule = POLICIES[title][0].format(n=n)
    Doc("_shared/policies", f"{title} 2027", "policy", rule,
        f"{rule} The rule applies from 1 January 2027.", start=day("2027-01-01"),
        recorded=day("2026-05-11"), status="proposed", trust="high_confidence")

# Undated gossip that contradicts the record, with low trust.
for n, vessel in enumerate(vessels[:8]):
    doc = Doc("operations/notes", f"Quayside Talk About {vessel.title}", "note",
              f"Someone says {vessel.title} has been sold.",
              f"Heard on the quay: {vessel.title} has been sold, or will be, or should be. "
              f"{pick(vessel.title + 'g', ['Nobody could say who told them.', 'The harbour desk knew nothing about it.', 'It was said last year too.'])}",
              base="episodic", start=day("2025-11-03") + timedelta(days=9 * n), ttl="P90D",
              decay="exponential", trust="low_confidence")
    doc.link("relates-to", vessel)
# Two targets dangle on purpose.
DOCS["operations/notes/quayside-talk-about-dunlin.md"].link("relates-to", "operations/notes/lost-logbook.md")
DOCS["operations/notes/quayside-talk-about-hesper.md"].link("relates-to", "board/minutes/winter-2019-board-minutes.md")

KINDS = {
    "team": "A group of staff with one duty", "supplier": "A company that sells equipment",
    "harbour": "A place where ferries land", "berth": "A place in a harbour where one vessel lies",
    "vessel": "A ferry in the fleet", "certificate": "A vessel's yearly permission to carry passengers",
    "system": "A piece of fixed or shipboard equipment", "route": "A regular sailing",
    "minutes": "The record of a board meeting", "incident": "Something that went wrong, on a date",
    "policy": "A rule, in dated versions", "decision": "A choice the board made",
    "procedure": "The steps of a task, in numbered issues", "course": "Training that ends in a test",
    "project": "Work with a budget and an end", "note": "Something heard and not checked",
}
RELATIONS = {
    "ServedBy": "A route is worked by a vessel", "BerthedAt": "A vessel has its home berth",
    "MaintainedBy": "A vessel is maintained by a team", "SuppliedBy": "A system is supplied by a company",
    "ManagedBy": "A harbour is managed by a team", "OwnedBy": "A policy is kept by a team",
    "RunBy": "A course is run by a team", "LedBy": "A project is led by a team",
    "CertifiedBy": "A vessel has a safety certificate", "DepartsFrom": "A route starts at a harbour",
    "Concerns": "An incident involved a vessel", "Teaches": "A course teaches a procedure",
}


def main():
    if ROOT.exists():
        shutil.rmtree(ROOT)
    for doc in DOCS.values():
        path = ROOT / doc.path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(doc.render(), encoding="utf-8")
    meta = ROOT / ".mif" / "ontologies"
    meta.mkdir(parents=True)
    bases = {}
    for doc in DOCS.values():
        bases.setdefault(doc.kind, doc.base)
    lines = ["# Invented. Written by fixtures/proving/build.py.", "ontology:", '  id: "skerrow-ferries"',
             '  version: "0.1.0"', '  description: "The invented ontology of the Skerrow Island Ferries vault"',
             "entity_types:"]
    for kind, what in KINDS.items():
        lines += [f'  - name: "{kind}"', f'    description: "{what}"', f'    base: "{bases[kind]}"',
                  "    schema:", "      required:", '        - "name"', "      properties:", "        name:",
                  '          type: "string"', "        status:", '          type: "string"', "          enum:"]
        lines += [f'            - "{s}"' for s in ("proposed", "active", "superseded", "rejected", "retired")]
    (meta / "skerrow-ferries.ontology.yaml").write_text("\n".join(lines) + "\n", encoding="utf-8")
    lines = ["# Relationship types of the proving vault, beyond the nine core types.", "relationship_types:"]
    for name, what in RELATIONS.items():
        lines += [f"  - name: {name}", "    namespace: ferry", f"    description: {what}"]
    lines += ["namespaces:", "  ferry: https://skerrow.example/ns/"]
    (ROOT / ".mif" / "config.yaml").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(DOCS)} documents")


if __name__ == "__main__":
    main()
