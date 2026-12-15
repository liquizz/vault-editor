"""Regenerate the synthetic reference independently with Python and OpenSSL."""
from pathlib import Path
from base64 import b64encode
from hashlib import pbkdf2_hmac
from subprocess import check_output

iv = b'tu89geji340t89u2'
key = pbkdf2_hmac('sha1', b64encode(b'PlayerData')[:8], iv, 1000, 32)
for name, data in [('sample', '{"vault":{"name":"București"},"extra":[12345678901234567890]}'),
                   ('invalid', 'bad JSON'), ('other', '{"other":true}')]:
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data.encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))

for name, amount in [('caps', '8287.0'), ('edited', '42.0')]:
    data = ('{"vault":{"storage":{"resources":{"Nuka": ' + amount +
            ', "NukaColaQuantum":3},"bonus":{"Nuka":2}}},"extra":12345678901234567890}')
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data.encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))

for name, amounts in [
    ('resources', ('99.10', '119.53', '98.20', '12.00', '1.00', '0.00', '8287.00')),
    ('stocked', ('0.00', '245.75', '4.50', '3.00', '12.00', '42.00', '19.00')),
]:
    data = ('{"vault":{"storage":{"resources":{"Food":%s,"Energy":%s,"Water":%s,'
            '"StimPack":%s,"RadAway":%s,"NukaColaQuantum":%s,"Nuka":%s,'
            '"Other":12345678901234567890},"bonus":{"Food":99.10}}},'
            '"previousVResources":{"Nuka":8287.00}}' % amounts)
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data.encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))

# Same display name, different IDs and health restrictions.
import json
people = [{
    "serializeId": i, "name": "Alex", "lastName": "Reed",
    "experience": {"currentLevel": 4, "experienceValue": 12000},
    "health": {"healthValue": 88, "maxHealth": 120, "radiationValue": rad,
               "permaDeath": False, "lastLevelUpdated": 4},
    "happiness": {"happinessValue": 70},
    "stats": {"stats": [{"value": j, "mod": 2, "exp": 123} for j in range(8)]}
} for i, rad in [(9, 0), (3, 5)]]
vault = {"vault": {"storage": {"resources": {"Nuka": 200}}},
         "dwellers": {"dwellers": people}}
for name in ['roster', 'roster-edited']:
    data = json.dumps(vault, ensure_ascii=False).encode()
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data)
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))
    vault["vault"]["storage"]["resources"]["Nuka"] = 42
    people[0]["name"] = 'Mări "Ana"'
    people[0]["experience"]["currentLevel"] = 5
    people[0]["health"]["healthValue"] = 100
    people[0]["happiness"]["happinessValue"] = 99.5
    people[0]["stats"]["stats"][1]["value"] = 10
    people[1]["lastName"] = "Long"
    people[1]["stats"]["stats"][7]["value"] = 9


def stock_item(item_id, category="Junk"):
    return {"id": item_id, "type": category, "hasBeenAssigned": False,
            "hasRandonWeaponBeenAssigned": False}


toy = stock_item("ToyCar")
locked = dict(toy, hasBeenAssigned=True)
unique = dict(stock_item("Cat", "Pet"), extraData={"uniqueName": "Dot"})
outfit = stock_item("FormalWear", "Outfit")
for name, items, caps, first in [
    ('inventory', [toy, locked, outfit, toy, unique], 200, 'Alex'),
    ('inventory-edited', [toy, locked, toy, unique, toy, stock_item("Globe")], 42, 'Sam'),
    ('inventory-empty', [], 200, 'Alex'),
]:
    data = {"vault": {"storage": {"resources": {"Nuka": caps}},
                      "inventory": {"items": items, "other": 123}},
            "dwellers": {"dwellers": [{"serializeId": 2, "name": first,
                                       "equipedOutfit": outfit}]}}
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=json.dumps(data, separators=(',', ':')).encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))

# Fictional, intentionally incomplete preview. Never install it in the game.
demo_people = []
for i, (first, last) in enumerate([("Ada", "Park"), ("Miles", "Chen"), ("Pia", "West"),
                                    ("Eli", "Lane"), ("Luz", "Vega"), ("Theo", "Bell")]):
    person = json.loads(json.dumps(people[0]))
    person.update(name=first, lastName=last, serializeId=i + 1)
    person["experience"]["currentLevel"] = i + 5
    person["happiness"]["happinessValue"] = 95 - 4*i
    person.update(pregnant=False, babyReady=False, WillGoToWasteland=False, WillBeEvicted=False,
                  IsEvictedWaitingForFollowers=False, wasTemporarilyAssigned=False, deathTime=-1)
    for stat, score in enumerate([(4, 6, 3, 5), (9, 3, 6, 8), (7, 5, 9, 4),
                                  (2, 4, 5, 9), (3, 9, 4, 6), (6, 7, 8, 2)][i]):
        person["stats"]["stats"][[1, 2, 5, 6][stat]]["value"] = score
    demo_people.append(person)
demo = {"vault": {"storage": {"resources": dict(Nuka=12540, Food=328, Water=240,
        Energy=410, StimPack=23, RadAway=14, NukaColaQuantum=18)},
        "inventory": {"items": [toy]*4 + [outfit]*2 + [stock_item("DeskFan")]*3
                       + [stock_item("Globe"), unique]}},
        "dwellers": {"dwellers": demo_people}}
demo["vault"]["rocks"] = [{"r": 3, "c": 2}, {"r": 2, "c": 21}]
rooms = demo["vault"]["rooms"] = []
for row, col, kind, size, level, assigned in [
    (0, 3, "Entrance", 2, 1, [1]),
    (0, 10, "LivingQuarters", 3, 2, []),
    (0, 19, "Storage", 2, 1, []),
    (1, 0, "Geothermal", 3, 3, [2, 3]),
    (1, 10, "Cafeteria", 3, 2, [4]),
    (1, 19, "WaterPlant", 2, 1, [5]),
    (2, 3, "Medbay", 2, 1, [6]),
    (2, 10, "ScienceLab", 2, 2, []),
    (3, 10, "LivingQuarters", 3, 1, []),
    (3, 19, "Storage", 2, 2, []),
] + [(floor, shaft, "Elevator", 1, 1, []) for floor in range(4) for shaft in [9, 25]]:
    rooms.append(dict(deserializeID=len(rooms)+1, type=kind, row=row, col=col,
                      mergeLevel=size, level=level, dwellers=assigned, rushTask=-1, mrHandyList=[], deadDwellers=[],
                      currentStateName="Working" if assigned else "Idle"))
    if kind != "ScienceLab":
        rooms[-1]["power"] = (row, col) != (3, 19)
    for person_id in assigned:
        demo_people[person_id-1]["savedRoom"] = len(rooms)
encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                          '-iv', iv.hex()], input=json.dumps(demo).encode())
Path(__file__).with_name('demo.b64').write_bytes(b64encode(encrypted))
