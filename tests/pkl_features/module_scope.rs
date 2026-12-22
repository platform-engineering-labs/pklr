//! What a module's functions, classes and type aliases see of each other and
//! of the modules that import, amend or extend it. Expected results are what
//! `pkl` 0.31 prints for the same files.

use super::*;
use serde_json::json;

/// Write `files` into a directory and evaluate the last of them.
fn eval_files(name: &str, files: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let temp = TestTempDir::new(name);
    let mut last = None;
    for (file, source) in files {
        let path = temp.path().join(file);
        std::fs::write(&path, source).unwrap();
        last = Some(path);
    }
    pklr::eval_to_json(&last.unwrap()).map_err(|error| error.to_string())
}

const THINGS: &str = r#"
const function make(n: Int): Thing = new Thing { size = n }
class Thing {
  size: Int
  function twice(): Thing = make(size * 2)
}
typealias Things = Listing<Thing>
"#;

#[test]
fn a_function_and_a_class_may_use_each_other() {
    let result = eval(&format!("{THINGS}\nb = make(4).twice()\n"));
    assert_eq!(result, json!({"b": {"size": 8}}));
    // The class is declared after the function that makes one.
    let result = eval(
        r#"
const function f() = new C {}
class C { v = 1; function g() = f().v }
b = new C {}.g()
"#,
    );
    assert_eq!(result, json!({"b": 1}));
}

#[test]
fn an_importer_calls_a_function_and_a_class_that_use_each_other() {
    let result = eval_files(
        "pklr_module_scope_mutual",
        &[
            ("lib.pkl", THINGS),
            (
                "main.pkl",
                "import \"lib.pkl\"\na = lib.make(4)\nb = lib.make(4).twice()\nc = new lib.Thing { size = 2 }.twice()\n",
            ),
        ],
    );
    assert_eq!(
        result.unwrap(),
        json!({"a": {"size": 4}, "b": {"size": 8}, "c": {"size": 4}})
    );
}

#[test]
fn a_new_takes_its_type_from_an_imported_alias() {
    let lib = r#"
class K { v: Int = 1 }
typealias KK = K
typealias Names = Listing<String>
typealias KM = Mapping<String, K>
typealias KL = Listing<K>
"#;
    let main = r#"
import "lib.pkl"
names: lib.Names = new { "x" }
k: lib.KK = new { v = 2 }
optional: lib.KK? = new { v = 5 }
byName: lib.KM = new { ["x"] = new { v = 3 } }
listed: lib.KL = new { new { v = 4 } }
nested: Listing<lib.KL> = new { new { new { v = 6 } } }
values: Mapping<String, lib.Names> = new { ["k"] = new { "z" } }
empty: lib.KL = new {}
class Q { ns: lib.Names = new { "q" } }
q = new Q {}
"#;
    let result = eval_files(
        "pklr_module_scope_imported_alias",
        &[("lib.pkl", lib), ("main.pkl", main)],
    );
    assert_eq!(
        result.unwrap(),
        json!({
            "names": ["x"],
            "k": {"v": 2},
            "optional": {"v": 5},
            "byName": {"x": {"v": 3}},
            "listed": [{"v": 4}],
            "nested": [[{"v": 6}]],
            "values": {"k": ["z"]},
            "empty": [],
            "q": {"ns": ["q"]},
        })
    );
}

#[test]
fn a_module_mirrors_itself_from_several_properties() {
    // Each of the two defaults mirrors the module, the other default with it.
    let result = eval_files(
        "pklr_module_scope_self_mirror",
        &[(
            "main.pkl",
            r#"
import "pkl:reflect"
function f() = 1
f = 2
m = reflect.Module(module).moduleClass.methods.keys
p = reflect.Module(module).moduleClass.properties.keys
"#,
        )],
    );
    assert_eq!(
        result.unwrap(),
        json!({"f": 2, "m": ["f"], "p": ["f", "m", "p"]})
    );
}

const UNDEFINED: &str = "Tried to read property `name` but its value is undefined.";

#[test]
fn a_module_that_amends_must_give_what_the_base_leaves_undefined() {
    let base = ("base.pkl", "name: String\nother: Int = 1\n");
    let child = ("child.pkl", "amends \"base.pkl\"\nother = 2\n");
    let eval_last = |name: &str, last: (&str, &str)| {
        eval_files(name, &[base, child, last]).map_err(|error| {
            error
                .strip_prefix("Eval error: ")
                .unwrap_or(&error)
                .to_string()
        })
    };
    assert_eq!(
        eval_last("pklr_undefined_amends", child).unwrap_err(),
        UNDEFINED
    );
    assert_eq!(
        eval_last(
            "pklr_undefined_chain",
            ("grand.pkl", "amends \"child.pkl\"\n")
        )
        .unwrap_err(),
        UNDEFINED
    );
    assert_eq!(
        eval_last(
            "pklr_undefined_given",
            ("given.pkl", "amends \"child.pkl\"\nname = \"late\"\n")
        )
        .unwrap(),
        json!({"name": "late", "other": 2})
    );
    // An importer that does not read the property is not stopped by it.
    assert_eq!(
        eval_last(
            "pklr_undefined_unread",
            ("main.pkl", "import \"child.pkl\"\nx = child.other\n")
        )
        .unwrap(),
        json!({"x": 2})
    );
    assert_eq!(
        eval_last(
            "pklr_undefined_read",
            ("main.pkl", "import \"child.pkl\"\nx = child.name\n")
        )
        .unwrap_err(),
        UNDEFINED
    );
}

#[test]
fn a_module_that_extends_must_give_what_the_base_leaves_undefined() {
    let base = (
        "base.pkl",
        "open module base\nname: String\nother: Int = 1\n",
    );
    let result = eval_files(
        "pklr_undefined_extends",
        &[base, ("ext.pkl", "extends \"base.pkl\"\nother = 3\n")],
    );
    assert!(result.unwrap_err().contains(UNDEFINED));
    let result = eval_files(
        "pklr_undefined_extends_given",
        &[base, ("ext.pkl", "extends \"base.pkl\"\nname = \"x\"\n")],
    );
    assert_eq!(result.unwrap(), json!({"name": "x", "other": 1}));
}

#[test]
fn what_a_base_computes_from_an_undefined_property_is_undefined() {
    let base = ("base.pkl", "name: String\nother: Int = 1\nuses = name\n");
    let result = eval_files(
        "pklr_undefined_derived",
        &[base, ("child.pkl", "amends \"base.pkl\"\nother = 2\n")],
    );
    assert!(result.unwrap_err().contains(UNDEFINED));
    let result = eval_files(
        "pklr_undefined_derived_given",
        &[base, ("child.pkl", "amends \"base.pkl\"\nname = \"n\"\n")],
    );
    assert_eq!(
        result.unwrap(),
        json!({"name": "n", "other": 1, "uses": "n"})
    );
    // A hidden property is not rendered, so nothing reads it.
    let result = eval_files(
        "pklr_undefined_hidden",
        &[
            ("base.pkl", "hidden name: String\nother: Int = 1\n"),
            ("child.pkl", "amends \"base.pkl\"\nother = 2\n"),
        ],
    );
    assert_eq!(result.unwrap(), json!({"other": 2}));
}

#[test]
fn a_local_of_the_name_does_not_give_an_undefined_property_a_value() {
    for (name, base, child) in [
        (
            "pklr_undefined_local_amends",
            "name: String\nother = 1\n",
            "amends \"base.pkl\"\nlocal name = \"local\"\n",
        ),
        (
            "pklr_undefined_local_extends",
            "open module base\nname: String\nother = 1\n",
            "extends \"base.pkl\"\nlocal name = \"local\"\n",
        ),
        (
            "pklr_undefined_local_read",
            "name: String\nother = 1\n",
            "amends \"base.pkl\"\nlocal name = \"local\"\nother = name.length\n",
        ),
        (
            "pklr_undefined_local_derived",
            "name: String\nother = 1\nuses = name\n",
            "amends \"base.pkl\"\nlocal name = \"local\"\n",
        ),
        (
            "pklr_undefined_local_method",
            "name: String\nother = 1\n",
            "amends \"base.pkl\"\nlocal function name() = \"m\"\n",
        ),
    ] {
        let result = eval_files(name, &[("base.pkl", base), ("child.pkl", child)]);
        assert!(result.unwrap_err().contains(UNDEFINED), "{name}");
    }
    // A module that amends further may still give it one, and an importer
    // that does not read it is not stopped.
    let files = [
        ("base.pkl", "name: String\nother = 1\n"),
        ("child.pkl", "amends \"base.pkl\"\nlocal name = \"local\"\n"),
    ];
    let given = eval_files(
        "pklr_undefined_local_given",
        &[
            files[0],
            files[1],
            ("given.pkl", "amends \"child.pkl\"\nname = \"given\"\n"),
        ],
    );
    assert_eq!(given.unwrap(), json!({"name": "given", "other": 1}));
    let unread = eval_files(
        "pklr_undefined_local_unread",
        &[
            files[0],
            files[1],
            ("main.pkl", "import \"child.pkl\"\nx = child.other\n"),
        ],
    );
    assert_eq!(unread.unwrap(), json!({"x": 1}));
}
