//! What is known of each thing in the Archive, in a few sentences. The full account, with page
//! numbers, is docs/history.md; nothing here may say more than that does.

use cc_sim::*;

/// How far a thing in the game can be trusted, what is known of it, and from whom.
pub struct Lore {
    pub grade: &'static str,
    pub text: &'static str,
    pub from: &'static str,
}
const fn l(grade: &'static str, text: &'static str, from: &'static str) -> Lore {
    Lore { grade, text, from }
}
const ATT: &str = "Attested";
const DEB: &str = "Debated";
const SIM: &str = "Simplified";

pub fn unit(k: UnitKind, c: Civ) -> Lore {
    match k {
        UnitKind::Settler => l(SIM, "Most people of the age worked the land, and what they grew fed everyone else. One settler here is farmer, woodcutter, miner and mason in turn. In life those were separate trades, and palaces kept lists of who did which.", "Cline"),
        UnitKind::Levy => l(ATT, "Hittite citizens could be called from their farms for a season's campaign, a garrison or building work. Being let off was a privilege, and kings had it written down. The club is a guess: maces have been found, but nothing shows Hittites fighting with them.", "Beal"),
        UnitKind::Spearman => l(ATT, "The spear was the foot soldier's weapon almost everywhere. Pictures from Crete show it far more often than the sword, over several centuries. That a line of spears stops chariots is the game's reading.", "Molloy"),
        UnitKind::Swordsman => l(ATT, "One bronze sword found at the Hittite capital says what it is: Tudhaliya shattered the land of Assuwa, and gave these swords to the storm god. The metal aboard a single merchant ship was enough for almost 5,000 more.", "Cline; Powell and others"),
        UnitKind::RoyalGuard if c == Civ::Egypt => l(ATT, "Sherden, first known in Egyptian service in the 14th century BC. Ramses II fought others of them, then took them into his own guard, and they were with him at Qadesh. The disc between the horns seems to be their mark.", "Oren, ed.; Santosuosso"),
        UnitKind::RoyalGuard => l(ATT, "The Hittite king had two bodies of guards, one of them with golden spears. At the inner gate of the palace a man of each stood watch, and they helped the doorman when the king came or went. Giving every people the same scale armour is simplified.", "Beal"),
        UnitKind::Slinger => l(DEB, "Enemies of the Hittites used slings. Whether the Hittites did is uncertain. Slings leave little behind, as the weapon is a strip of cloth or leather and the shot may be any smooth pebble. Handing them to every people is simplified.", "Beal"),
        UnitKind::Archer => l(ATT, "The bow was the weapon that decided things. Chariot crews shot from the move, and when the raiders' ships came to Egypt their javelins could not reach the archers who were shooting at them.", "Oren, ed."),
        UnitKind::Outrunner => l(ATT, "Of the four Egyptian riders in the pictures of Qadesh, three are labelled as scouts. Hittite messengers rode as well. Armies did not yet fight on horseback: that came some centuries later.", "Schulman; Beal"),
        UnitKind::Chariot => l(ATT, "A driver and a bowman, on two wheels and behind two horses. In Egypt and across the Near East the bow was the chariot's weapon. They needed open ground: a king of Assyria left his behind when he went up into the mountains.", "Littauer and Crouwel; Olmstead"),
        UnitKind::Ram => l(ATT, "Rams and siege towers both appear in letters from Mari of about 1770 BC. In one, a prince takes a town with them in seven days. Machines that threw stones came more than a thousand years later, so there are none here.", "Bauer"),
        UnitKind::SiegeTower => l(ATT, "Known from the same letters as the ram. That the archers on top can bring down a building is simplified. So is letting everyone have one: at Megiddo the Egyptians had to starve the city out for seven months.", "Bauer"),
        UnitKind::NubianBowman => l(ATT, "Egypt took archers from Nubia into its armies for many centuries. How quickly they shot is not recorded. The quick rhythm is the game's way of telling them apart.", ""),
        UnitKind::PanoplyBearer => l(ATT, "A whole suit of bronze plates was found in a grave at Dendra, with a helmet of boar's tusks. A copy of about fifteen kilograms has been fought in on foot. How common such armour was is debated.", "Molloy"),
        UnitKind::Sapper => l(DEB, "Tunnels at sieges are known from the Mari letters and from the Hittites. Tiglath-Pileser I had roads cut through mountains with bronze axes, and took a city behind three walls of burnt brick. That Assyrians dug under walls in his time is an inference.", "Beal; Olmstead"),
        UnitKind::Maryannu => l(ATT, "A king's charter made a man a maryannu, just below the nobility. They are known from Ugarit and other lands that had once been under Mittanni. Many fought from chariots, though not all did.", "Beal"),
        UnitKind::Gazelle => l(SIM, "Kings hunted for glory: Tiglath-Pileser I claims 120 lions on foot and 800 from his chariot. Ordinary people ate far more mutton than game. The game leaves out their flocks.", "Olmstead"),
        UnitKind::FishingBoat => l(SIM, "Fish hooks and net weights are common finds, and there was fishing gear even aboard the merchant ship lost at Uluburun. The small boats themselves have not lasted, so this one is a guess.", "Pulak"),
        UnitKind::Merchantman => l(ATT, "Modelled on the ship lost at Uluburun about 1300 BC. She was some fifty feet long, of cedar planks held by pegged joints, and carried ten tons of Cypriot copper, one of tin, and goods from at least seven lands.", "Cline; Monroe"),
        UnitKind::Galley => l(DEB, "Tablets from Pylos list rowers, and at Medinet Habu the Egyptian ships are full of archers. Whether anyone yet built ships only for war is unproven: many were probably merchantmen pressed into service.", "Beal; Oren, ed."),
        UnitKind::BoardingShip => l(ATT, "The great relief at Medinet Habu shows the fight at sea as one of bows, long spears and grappling hooks. No ship of the age had a ram. The earliest one claimed is some three centuries later.", "Oren, ed."),
        UnitKind::HeavyChariot => l(DEB, "Three men to a Hittite chariot surprised the Egyptians at Qadesh. What the third did is argued over. Here he holds the shield, with two spears at the back. Scales of armour were found at the Hittite capital, and the horses wore them too.", "Beal; Wernick"),
        UnitKind::ChariotWarrior => l(DEB, "Around the Aegean no picture shows a bow on a chariot. Some scholars think that warriors were driven to battle and stepped down to fight. Others have them fight from the car. The game follows the first, and gives the Minoans the same by analogy.", "Littauer and Crouwel; Molloy"),
        UnitKind::GreatShield => l(ATT, "A shield as tall as a man, of hide over wicker and pinched at the waist, shaped how Crete fought for centuries. He costs no copper because the island has no source worth working. His spearhead would still have been bronze.", "Molloy"),
        UnitKind::OxCart => l(DEB, "At Medinet Habu women and children sit in ox-carts in the middle of a battle. They were long read as a people looking for a new home. One scholar takes them for villagers of the Levant, running from the Egyptian army.", "Cline; Drews"),
        UnitKind::SeaRaider => l(ATT, "The tall cap of feathers or reeds marks the Peleset, the Tjekker and their allies. They carried round shields, swords and spears, and are never shown with a bow. Where they came from is still unknown.", "Cline; Oren, ed."),
        UnitKind::HornedRaider => l(ATT, "Horned helmets mark the Sherden, and perhaps the Shekelesh. They were no strangers, having served in Egyptian garrisons long before the raids. That their name sounds like Sardinia proves little.", "Oren, ed."),
        UnitKind::RaiderShip | UnitKind::HornedShip => l(DEB, "Five are carved at Medinet Habu, each with a bird's head at both ends and one people aboard: three crews in feathers, two in horns. No oars are shown. Some say that these ships only sailed, others that raiders must have been able to row.", "Oren, ed."),
        UnitKind::LandRaider => l(ATT, "Assyria and Babylonia met no Sea Peoples. The Mushki came down on them out of the mountains, 20,000 strong under five kings, and later the Aramaeans and Sutians out of the dry lands. Their dress here follows how Egyptians drew their eastern neighbours.", "Olmstead; Neumann and Parpola"),
        UnitKind::King => l(ATT, "Kings of the age led in person, or had it carved that they did. Thutmose III waited at the mouth of the pass until his last man was through. Ramses II was caught in his own camp at Qadesh. In the stories a king who falls loses everything.", "Breasted; Santosuosso"),
        UnitKind::Physician => l(ATT, "Kings asked one another for physicians as they did for gold. Muwatalli of Hatti had one from Babylon, who married there and never went home. That any marched with an army is an inference.", "Cline; Bauer"),
        UnitKind::Caravan => l(ATT, "About 1900 BC merchants of Ashur walked donkeys a thousand kilometres to Kanesh in Anatolia, with tin and cloth, and sent silver home. Thousands of their letters survive. They kept together partly for fear of robbers.", "Dercksen"),
        UnitKind::IngotShip => l(DEB, "The cargo is that of the Uluburun ship: 354 ingots of copper in the shape of an ox hide, most of it from Cyprus. Whose ship she was is unknown. A smaller wreck of about 1200 BC was probably Cypriot.", "Cline; Monroe"),
    }
}

pub fn building(k: BuildingKind) -> Lore {
    match k {
        BuildingKind::Palace => l(ATT, "A palace was the king's house, and also the storehouse, workshop and record office of his land. At Pylos the last fire was so fierce that it baked the clay tablets of the archive, which is why they can still be read.", "Cline"),
        BuildingKind::Dwelling => l(SIM, "Houses of mud brick with flat roofs stood across most of the region. Here every people builds alike, though the Mycenaeans and others had styles of their own.", ""),
        BuildingKind::Granary => l(ATT, "Rows of domed silos, after Egyptian models and paintings. A Hittite governor was told to look after the grain sown for his garrison, take it in, and put it into the granary.", "Beal"),
        BuildingKind::Storehouse => l(ATT, "Palaces kept oil, wine and grain in rooms full of tall jars. In the fire that ended Pylos some of the jars melted.", "Cline"),
        BuildingKind::Field => l(ATT, "Along the great rivers farmers dug reservoirs to hold the flood and canals to spread it. Elsewhere they waited for rain. That made a dry century harder on some peoples than on others.", "Bauer; Knapp and Manning"),
        BuildingKind::MusterYard => l(SIM, "Hittites called up for a season swore an oath to the king. Whoever broke it, let the storm god break his plough, and let weeds come up in his field and not wheat. Where they drilled, if they drilled, is not known.", "Beal"),
        BuildingKind::BowLodge => l(SIM, "An old Hittite story tells how chariot fighters practised before the king. Whoever hit the mark was given wine. Whoever missed got a bitter cup, and had to run naked. A house only for archers is invented.", "Beal"),
        BuildingKind::Stables => l(ATT, "One officer at Ugarit had 2,000 horses in his care, by one count enough for a thousand chariots. The viceroy at Carchemish was less impressed, and complained of starved horses.", "Astour; Oren, ed."),
        BuildingKind::Smithy => l(ATT, "Bronze is about nine parts of copper to one of tin. The ship lost at Uluburun carried the two in almost exactly that measure.", "Cline; Powell and others"),
        BuildingKind::Exchange => l(ATT, "The merchants of Ashur had houses of their own below the walls of Kanesh, with their letters still in them. In later centuries merchants often carried the letters of kings as well, so envoys set out from here.", "Dercksen; Cline"),
        BuildingKind::SiegeYard => l(SIM, "A Hittite commander wrote home that he could not take a city by battering it, by digging under it or by building a ramp. The means were known, then, and did not always work. A yard to build them in is invented.", "Beal"),
        BuildingKind::Watchtower => l(ATT, "The title of a Hittite governor on the border meant lord of the watchtower. Scouts held the towers by day. At dusk they saw the people and the animals inside, barred the gates, and slept behind them.", "Beal"),
        BuildingKind::Palisade => l(ATT, "When Thutmose III could not storm Megiddo, he had the town's own fruit trees cut down, built a wall of them round the city, and gave the wall a name.", "Breasted"),
        BuildingKind::Gate => l(ATT, "Hittite standing orders have the gates barred every evening once the workers and the herds are in. In the morning scouts look over the ground before anyone goes out again.", "Beal"),
        BuildingKind::Monument => l(SIM, "Over its door is a winged disc of the sun, a sign used in Egypt, Hatti and Assyria. One temple stands here for eight peoples who worshipped in very different ones. That holding it wins the age is the game's rule.", ""),
        BuildingKind::Harbour => l(SIM, "Ugarit had its harbour a short walk from the city. Most ships of the time lay at anchor in a sheltered bay or were drawn up on the sand, so the built quay is simplified.", ""),
        BuildingKind::Tent => l(ATT, "The pictures of Qadesh show the pharaoh's tent in the middle of his camp, inside a wall of shields. It stands only in the stories.", "Breasted"),
    }
}

pub fn craft(t: Tech) -> Lore {
    match t {
        Tech::Irrigation => l(ATT, "Canals and reservoirs were a work for whole towns, and somebody had to see the water fairly shared. Kings boasted of the canals they dug.", "Bauer"),
        Tech::SeedStores => l(ATT, "Seed kept back is next year's bread. One Hittite governor was scolded, twice, for sending seed grain to the wrong places in his district.", "Beal"),
        Tech::SharpAxes => l(ATT, "Tiglath-Pileser I had his men cut a road through the mountains with axes of bronze, then fell plane trees to bridge the river beyond.", "Olmstead"),
        Tech::KilnWorks => l(ATT, "Most brick was only dried in the sun. Burnt brick cost fuel and was kept for what had to last: one mountain stronghold had three walls of it.", "Olmstead"),
        Tech::DeepShafts => l(ATT, "Cyprus was the great source of copper. Egypt also worked mines at Timna in the desert, and its last pharaoh to be named there is Ramses V, a generation after the raids.", "Cline"),
        Tech::OxCarts => l(ATT, "Carts drawn by oxen are carved at Medinet Habu, with women and children in them. Who those families were is one of the great arguments about the Sea Peoples.", "Drews; Cline"),
        Tech::ForgedBlades => l(ATT, "Bronze cannot be hardened by quenching, as steel can. Smiths hammered the edge cold, which makes it harder, and did so again whenever it grew blunt.", ""),
        Tech::TinBronze => l(DEB, "Tin came from far away. A third of the tin aboard the Uluburun ship has been traced to Central Asia, and nearly all the rest to the Taurus mountains. Other scholars doubt that the sources can be told apart so surely.", "Powell and others"),
        Tech::HideArmour => l(ATT, "Hide was the everyday armour, stretched over wicker for a shield. It rots, so far less of it is found than was worn.", "Molloy"),
        Tech::ScaleArmour => l(ATT, "Hundreds of small bronze plates, sewn on in rows like the scales of a fish. Many were found at the Hittite capital. The striped robes in Egyptian pictures of Hittites probably show it.", "Beal"),
        Tech::ReedArrows => l(ATT, "A reed is light, straight and grows by every river. Egyptian arrows were made of it, with a wooden foreshaft and a head of bronze, flint or bone.", ""),
        Tech::CompositeBows => l(ATT, "Wood, horn and sinew, glued together, shoot much farther than wood alone. Such bows may have helped the Hyksos to take Egypt, along with chariots, in the 17th century BC.", "Cline"),
        Tech::StoneFootings => l(SIM, "Walls of mud brick stood on a few courses of stone to keep out the damp. That this helped in an earthquake is the game's guess.", ""),
        Tech::HorseBreeding => l(ATT, "The Hittites had a master of horses from Mittanni, Kikkuli, whose work on training them survives. A king promised his governor at Tapigga horses, and they were worth a letter.", "Beal"),
        Tech::DragNets => l(ATT, "Lead weights for nets were found with the ship lost at Uluburun, beside hooks for lines. The crew fished on the way.", "Pulak"),
        Tech::CedarHulls => l(ATT, "The Uluburun ship was built of cedar of Lebanon. Her planks were joined edge to edge with tenons and pegs. When she was found, the oldest ship known to be built like that was a thousand years younger.", "Cline"),
        Tech::BrailedSails => l(ATT, "At Medinet Habu the sails of both sides have no spar along the foot, and can be drawn up with ropes. A crew could take in sail quickly before a fight.", "Oren, ed."),
    }
}

pub fn age(e: Era) -> (&'static str, Lore) {
    match e {
        Era::Early => ("About 3000 BC", l(ATT, "The Bronze Age of the eastern Mediterranean runs from about 3000 BC to a little after 1200 BC. It opens with the first cities on the great rivers, and with writing.", "Cline; Bauer")),
        Era::Middle => ("About 2000 BC", l(ATT, "Palaces rise on Crete, merchants walk from Ashur to Anatolia, and the kings of Mari write letters about sieges, lions and ice.", "Cline; Dercksen; Bauer")),
        Era::Late => ("About 1550 BC", l(ATT, "Egypt drives out the Hyksos and marches into Canaan. Chariots decide battles, and Hittites, Egyptians and Mycenaeans trade, marry and quarrel across the same sea.", "Cline")),
        Era::Great => ("About 1350 BC", l(ATT, "The rulers of the Amarna letters call one another brother and ask for more gold. This belongs to the Late Bronze Age, and is split off to give the game a fourth step.", "Cline")),
    }
}

pub fn people(c: Civ) -> Lore {
    match c {
        Civ::Egypt => l(ATT, "The only great kingdom to say that it stopped the Sea Peoples. The victory was dear: within a few decades Egypt had lost its lands in Canaan, there was hunger at home, and rival rulers divided the country. It lived on, but was never again so great.", "Cline"),
        Civ::Hatti => l(ATT, "The empire of central Anatolia ended with two men calling themselves Great King at once. Its capital burned and was left empty, and in time it was almost forgotten. Smaller kingdoms in the south, Carchemish first among them, kept up its ways.", "Oren, ed.; Cline"),
        Civ::Mycenae => l(DEB, "The palaces ran a tight economy, and a few bad harvests may have been enough to break it. With them went the scribes: Greece lost the art of writing for some centuries. The Dorian invasion of older books has left no trace in the ground.", "Cline; Oren, ed."),
        Civ::Crete => l(DEB, "Egyptians called them Keftiu and painted them bringing gifts. That they once ruled the seas is a later Greek claim, now questioned. By the time of the collapse Greek was already written in their palaces.", "Cline; Molloy"),
        Civ::Cyprus => l(ATT, "One king of Alashiya sent Egypt some thirty thousand pounds of copper in a single shipment. After the collapse the island changed course and did well, among the first to work iron on a large scale.", "Cline"),
        Civ::Canaan => l(ATT, "The harbour kings traded with everyone. Ugarit burned and stayed empty. Cities farther south, Tyre, Sidon and Byblos, came through, and we know their people as the Phoenicians. The alphabet you are reading goes back to theirs.", "Cline; Astour"),
        Civ::Assyria => l(ATT, "Assyria took what it needed by war and tribute, and wrote down how much. It outlasted the collapse by a century, was worn down by Aramaeans and failed harvests, and then returned as the greatest empire yet seen.", "Olmstead; Postgate; Cline"),
        Civ::Babylon => l(ATT, "Under its Kassite kings Babylon wrote letters as an equal to Egypt and Hatti, and lent them its healers. Famine and raids by Aramaeans and Sutians reached it about a century after the Sea Peoples.", "Cline; Neumann and Parpola"),
    }
}

/// One trouble of the collapse: its name, when, what it does in a match, and what is known.
pub struct Trouble {
    pub name: &'static str,
    pub when: &'static str,
    pub does: &'static str,
    pub lore: Lore,
    pub shown: Exhibit,
    pub civ: Civ,
}
pub static TROUBLES: [Trouble; 8] = [
    Trouble {
        name: "Drought", when: "From the late 13th century BC", civ: Civ::Mycenae, shown: Exhibit::Dry(BuildingKind::Field),
        does: "Opens the collapse. Every harvest shrinks, by a quarter for the hardiest people and by nearly half for the frailest.",
        lore: l(DEB, "The climate grew drier between the 13th and the 10th century BC, and stayed so for a long time. How much that explains, and whether the dates are good enough to say what came first, is argued over.", "Knapp and Manning; Cline"),
    },
    Trouble {
        name: "Famine", when: "The last decades before 1185 BC", civ: Civ::Hatti, shown: Exhibit::Dry(BuildingKind::Granary),
        does: "Your people eat from the stores every fifteen seconds. Up to four Granaries make the food go further. The hungry grow restless.",
        lore: l(ATT, "A letter from the Hittite court asks Ugarit for a ship to carry grain, as a matter of life or death. At Emar on the Euphrates years were named after the price of grain, and each year a shekel of silver bought less.", "Astour; Oren, ed."),
    },
    Trouble {
        name: "The First Raiders", when: "1207 BC", civ: Civ::Egypt, shown: Exhibit::Band(UnitKind::HornedRaider),
        does: "Horned men come out of the sea two minutes into the collapse, and make for each people in turn.",
        lore: l(ATT, "Merneptah of Egypt names the Shardana, Shekelesh, Eqwesh, Lukka and Teresh among those he beat in his fifth year. What most of them wore is not known, so in the game the whole first wave wears horns, for the Sherden.", "Cline; Oren, ed."),
    },
    Trouble {
        name: "The Sea Peoples", when: "1177 BC", civ: Civ::Egypt, shown: Exhibit::Band(UnitKind::SeaRaider),
        does: "The greater wave, eight minutes in. It comes by land and by sea where there is a way for both.",
        lore: l(DEB, "Ramses III says that no land could stand before them. A people on the move with its families, or bands of raiders whom the king made larger than they were? Scholars have argued it both ways from the same carvings.", "Cline; Drews; Oren, ed."),
    },
    Trouble {
        name: "Raiders Overland", when: "About 1115 to 1047 BC", civ: Civ::Assyria, shown: Exhibit::Band(UnitKind::LandRaider),
        does: "Assyrians and Babylonians get these in place of the Sea Peoples, unless they live on an island.",
        lore: l(ATT, "The Mushki came first, then Aramaeans and Sutians, almost month by month in some years. The game lets them come when the Sea Peoples do. In truth they were a century later.", "Olmstead; Neumann and Parpola"),
    },
    Trouble {
        name: "The Tin Road Cut", when: "During the 12th century BC", civ: Civ::Babylon, shown: Exhibit::Unit(UnitKind::Caravan),
        does: "Bronze needs more copper for everyone from now on, and merchants bring home less the harder their people falls.",
        lore: l(DEB, "Every sword needed tin from lands far away. When the palaces fell nobody was left to order it. Trade shrank and changed hands more than it ended, and Cyprus and the Phoenicians did well out of what came next.", "Cline"),
    },
    Trouble {
        name: "Earthquakes", when: "About 1225 to 1175 BC", civ: Civ::Mycenae, shown: Exhibit::Ruin,
        does: "Each town shakes at a time of its own, up to three times. Stone Footings halve the harm. Mend walls before the next raid.",
        lore: l(DEB, "Leaning walls, and people crushed beneath them, have been dug up in several towns of the time. Some see a storm of earthquakes that went on for fifty years. Others find the evidence at the single sites too weak for that.", "Cline; Knapp and Manning"),
    },
    Trouble {
        name: "Revolt", when: "The years around 1200 BC", civ: Civ::Hatti, shown: Exhibit::Band(UnitKind::Levy),
        does: "Hunger, earthquakes and losses raise unrest. When it boils over, your own people take up clubs against your Palace.",
        lore: l(DEB, "One of those who dug at Hazor in Canaan thinks that its own people rose against the palace, for there is no sign of invaders. Another blames a foreign army. An uprising has been suggested for several cities and proved for none.", "Cline"),
    },
];
