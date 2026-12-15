use vault_core::*;
#[test]
fn matches_openssl() {
    let sample = include_str!("sample.b64");
    let result = verified_copy(format!(" \r\n{sample}\n").as_bytes()).unwrap();
    assert_eq!(result.file, sample.as_bytes());
    assert_eq!(result.sections, 2);
}
#[test]
fn rejects_bad_input() {
    for (input, expected) in [
        (&b""[..], Error::Size),
        (b"???", Error::Encoding),
        (b"AAAA", Error::Cipher),
        (include_bytes!("invalid.b64"), Error::Document),
        (include_bytes!("other.b64"), Error::Document),
    ] {
        assert_eq!(verified_copy(input).unwrap_err(), expected);
    }
    assert_eq!(
        verified_copy(&vec![0; MAX_BYTES + 1]).unwrap_err(),
        Error::Size
    );
}

#[test]
fn changes_only_caps_and_retains_original() {
    let source = include_bytes!("caps.b64");
    let save = Save::open(source).unwrap();
    assert_eq!(save.caps(), Some(8287));
    assert_eq!(
        save.export(Some(42)).unwrap().file,
        include_bytes!("edited.b64")
    );
    for n in [0, MAX_CAPS] {
        assert_eq!(
            Save::open(&save.export(Some(n)).unwrap().file)
                .unwrap()
                .caps(),
            Some(n)
        );
    }
    assert_eq!(save.export(None).unwrap().file, source);
    assert_eq!(
        save.export(Some(MAX_CAPS + 1)).unwrap_err(),
        Error::InvalidCaps
    );
    let no_caps = Save::open(include_bytes!("sample.b64")).unwrap();
    assert_eq!(no_caps.export(Some(1)).unwrap_err(), Error::InvalidCaps);
}

#[test]
fn edits_are_atomic_and_byte_exact() {
    use Resource::*;
    let save = Save::open(include_bytes!("resources.b64")).unwrap();
    let mut changes = Changes::from([
        (Caps, "19".into()),
        (Food, "0".into()),
        (Power, "245.75".into()),
        (Water, "4.5".into()),
        (Stimpaks, "3".into()),
        (RadAway, "12".into()),
        (Quantum, "42".into()),
    ]);
    assert_eq!(
        save.export_resources(&changes).unwrap().file,
        include_bytes!("stocked.b64")
    );
    for (kind, bad) in [
        (Food, "2.001"),
        (Water, "-1"),
        (Power, "999999.1"),
        (Quantum, "1.2"),
        (Stimpaks, ".1"),
        (RadAway, "2e3"),
    ] {
        let old = changes.insert(kind, bad.into()).unwrap();
        assert_eq!(
            save.export_resources(&changes).unwrap_err(),
            Error::InvalidResource(kind)
        );
        changes.insert(kind, old);
    }
    assert_eq!(
        save.export(None).unwrap().file,
        include_bytes!("resources.b64")
    );
}

#[test]
fn roster_targets_ids_and_preserves_equipment_and_xp() {
    let save = Save::open(include_bytes!("roster.b64")).unwrap();
    let changes = DwellerChanges::from([
        ((9, "First name"), "Mări \"Ana\"".into()),
        ((9, "Level"), "5".into()),
        ((9, "Health"), "100".into()),
        ((9, "Happiness"), "99.5".into()),
        ((9, "Strength"), "10".into()),
        ((3, "Last name"), "Long".into()),
        ((3, "Luck"), "9".into()),
    ]);
    let resources = Changes::from([(Resource::Caps, "42".into())]);
    assert_eq!(
        save.export_all(&resources, &changes).unwrap().file,
        include_bytes!("roster-edited.b64")
    );
    for (id, key, value) in [
        (9, "Level", "51"),
        (9, "Luck", "0"),
        (9, "Health", "121"),
        (3, "Health", "100"),
        (9, "Happiness", "101"),
        (9, "First name", ""),
        (100, "Level", "1"),
        (9, "unknown", "1"),
    ] {
        assert_eq!(
            save.export_all(
                &resources,
                &DwellerChanges::from([((id, key), value.into())])
            )
            .unwrap_err(),
            Error::InvalidDweller
        );
    }
}

#[test]
fn inventory_keeps_locked_items_and_equipped_gear() {
    let save = Save::open(include_bytes!("inventory.b64")).unwrap();
    let items = save.inventory();
    let find = |id: &str| items.iter().position(|i| i.id == id && i.editable).unwrap();
    assert_eq!(items[find("ToyCar")].quantity, 2);
    let stock = InventoryChanges::from([
        (find("ToyCar"), 3),
        (find("FormalWear"), 0),
        (find("Globe"), 1),
    ]);
    let result = save
        .export_with_inventory(
            &Changes::from([(Resource::Caps, "42".into())]),
            &DwellerChanges::from([((2, "First name"), "Sam".into())]),
            &stock,
        )
        .unwrap();
    assert_eq!(result.file, include_bytes!("inventory-edited.b64"));
    for (id, n) in [(1, 0), (3, 2), (usize::MAX, 0), (0, 1000)] {
        assert_eq!(
            save.export_with_inventory(
                &Changes::new(),
                &DwellerChanges::new(),
                &InventoryChanges::from([(id, n)])
            )
            .unwrap_err(),
            Error::InvalidInventory
        );
    }
}

#[test]
fn empty_inventory_can_be_stocked() {
    let save = Save::open(include_bytes!("inventory-empty.b64")).unwrap();
    let idx = save
        .inventory()
        .iter()
        .position(|i| i.id == "Globe")
        .unwrap();
    let result = save
        .export_with_inventory(
            &Changes::new(),
            &DwellerChanges::new(),
            &InventoryChanges::from([(idx, 2)]),
        )
        .unwrap();
    let reopened = Save::open(&result.file).unwrap();
    assert_eq!(
        reopened
            .inventory()
            .iter()
            .find(|i| i.id == "Globe")
            .unwrap()
            .quantity,
        2
    );
}
