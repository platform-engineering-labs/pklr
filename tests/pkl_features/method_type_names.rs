//! A method that has the name of a class or type alias of its module, as
//! `pkl:semver` has `function Version(...)` and `class Version`. Pkl keeps
//! methods and types in separate namespaces. Expected results are what `pkl`
//! 0.31 prints for the same snippets.

use super::*;
use serde_json::json;

const CLASH: &str = r#"
function V(v: String): V = new V { major = v.toInt() }
class V {
  major: Int
  function bump(): V = new V { major = outer.major + 1 }
  function V(): Int = major
}
typealias W = Int
function W(): W = 1
"#;

/// Write `lib.pkl` with [`CLASH`] under `header`, and `main.pkl` beside it.
fn eval_with_lib(name: &str, header: &str, main: &str) -> serde_json::Value {
    let temp = TestTempDir::new(name);
    std::fs::write(temp.path().join("lib.pkl"), format!("{header}{CLASH}")).unwrap();
    let path = temp.path().join("main.pkl");
    std::fs::write(&path, main).unwrap();
    pklr::eval_to_json(&path).unwrap()
}

#[test]
fn a_call_names_the_method_and_a_type_position_the_class() {
    let result = eval(&format!(
        r#"{CLASH}
x = V("7")
y: V = V("8")
z = y.bump()
own = x.V()
isV = x is V
made = new V {{ major = 1 }}
l: Listing<V> = new {{ V("1"); V("2") }}
m: Mapping<String, V> = new {{ ["a"] = V("3") }}
o: V? = null
cls = x.getClass().simpleName
viaModule = module.V("4")
viaThis = this.V("5")
w: W = W()
"#
    ));
    assert_eq!(
        result,
        json!({
            "x": {"major": 7},
            "y": {"major": 8},
            "z": {"major": 9},
            "own": 7,
            "isV": true,
            "made": {"major": 1},
            "l": [{"major": 1}, {"major": 2}],
            "m": {"a": {"major": 3}},
            "o": null,
            "cls": "V",
            "viaModule": {"major": 4},
            "viaThis": {"major": 5},
            "w": 1,
        })
    );
}

#[test]
fn a_local_method_may_have_the_name_of_a_local_class() {
    let result = eval(
        r#"
local const function Pt(x: Int): Pt = new Pt { v = x }
local class Pt { v: Int }
class Holder { p: Pt = Pt(1); q: Listing<Pt> }
h = new Holder { q { Pt(2); new Pt { v = 3 } } }
local f = (it: Pt) -> it.v
g = f.apply(Pt(5))
"#,
    );
    assert_eq!(
        result,
        json!({"h": {"p": {"v": 1}, "q": [{"v": 2}, {"v": 3}]}, "g": 5})
    );
}

#[test]
fn the_type_is_still_checked() {
    let error = eval_fails(&format!("{CLASH}\ny: V = \"nope\"\n"));
    assert!(error.contains("but got type `String`"), "{error}");
}

#[test]
fn errors_name_the_method_as_written() {
    let error = eval_fails(&format!("{CLASH}\nclass K {{ k = V(\"3\") }}\n"));
    assert_eq!(
        error,
        "Cannot call method `V` from here because it is not `const`."
    );
    let error = eval_fails(&format!("{CLASH}\nx = V(\"1\", \"2\")\n"));
    assert!(!error.contains('\0'), "{error:?}");
}

#[test]
fn a_method_may_call_the_one_it_overrides() {
    let result = eval(
        r#"
open class A { function V(s: String): V = new V { major = 1 } }
class V { major: Int }
class B extends A { function V(s: String): V = super.V(s) }
x = new B {}.V("a")
"#,
    );
    assert_eq!(result, json!({"x": {"major": 1}}));
}

#[test]
fn an_importer_reaches_both_the_method_and_the_type() {
    let result = eval_with_lib(
        "pklr_test_method_type_import",
        "",
        r#"
import "lib.pkl"
a: lib.V = lib.V("3")
own = a.V()
b = lib.W()
c: lib.W = 2
d = a is lib.V
e = new lib.V { major = 9 }
f = import("lib.pkl").V("6").major
"#,
    );
    assert_eq!(
        result,
        json!({
            "a": {"major": 3},
            "own": 3,
            "b": 1,
            "c": 2,
            "d": true,
            "e": {"major": 9},
            "f": 6,
        })
    );
}

#[test]
fn a_module_inherits_both_from_the_module_it_extends() {
    let temp = TestTempDir::new("pklr_test_method_type_extends");
    std::fs::write(
        temp.path().join("lib.pkl"),
        format!("open module lib\n{CLASH}"),
    )
    .unwrap();
    std::fs::write(
        temp.path().join("child.pkl"),
        "extends \"lib.pkl\"\nq = V(\"9\").V() + W()\nclass K { k: V = new V { major = 2 } }\n",
    )
    .unwrap();
    assert_eq!(
        pklr::eval_to_json(&temp.path().join("child.pkl")).unwrap(),
        json!({"q": 10})
    );
    let main = temp.path().join("main.pkl");
    std::fs::write(
        &main,
        r#"
import "child.pkl"
a = child.V("3").V()
b = child.W()
k = new child.K {}.k.V()
z = child.V("1") is child.V
"#,
    )
    .unwrap();
    assert_eq!(
        pklr::eval_to_json(&main).unwrap(),
        json!({"a": 3, "b": 1, "k": 2, "z": true})
    );
}

#[test]
fn a_module_inherits_both_from_the_module_it_amends() {
    let temp = TestTempDir::new("pklr_test_method_type_amends");
    std::fs::write(temp.path().join("lib.pkl"), CLASH).unwrap();
    std::fs::write(temp.path().join("amended.pkl"), "amends \"lib.pkl\"\n").unwrap();
    let main = temp.path().join("main.pkl");
    std::fs::write(
        &main,
        "import \"amended.pkl\"\na = amended.V(\"3\").V()\nb = amended.W()\n",
    )
    .unwrap();
    assert_eq!(pklr::eval_to_json(&main).unwrap(), json!({"a": 3, "b": 1}));
}

// ============================================================
// pkl:semver
// ============================================================

#[test]
fn semver_parses_compares_and_prints_versions() {
    let result = eval(
        r#"
import "pkl:semver"
v: semver.Version = semver.Version("1.2.3-rc.1+build.5")
s = v.toString()
text = "\(semver.Version("1.2.3"))"
lt = semver.Version("1.2.3").isLessThan(semver.Version("1.10.0"))
ok = semver.isValid("1.2.3")
bad = semver.isValid("1.2")
p = semver.parseOrNull("x")
cmp = semver.comparator.apply(semver.Version("2.0.0"), semver.Version("1.0.0"))
norm = semver.Version("1.2.3-rc.1").isNormal()
major = v.major
pre = v.preRelease
l: Listing<semver.Version> = new { semver.Version("0.1.0") }
class Pkg { version: semver.Version }
pk = new Pkg { version = semver.Version("3.4.5") }
eq = semver.Version("1.0.0") == semver.Version("1.0.0")
isv = v is semver.Version
"#,
    );
    assert_eq!(
        result,
        json!({
            "v": {"major": 1, "minor": 2, "patch": 3, "preRelease": "rc.1", "build": "build.5"},
            "s": "1.2.3-rc.1+build.5",
            "text": "1.2.3",
            "lt": true,
            "ok": true,
            "bad": false,
            "p": null,
            "cmp": false,
            "norm": false,
            "major": 1,
            "pre": "rc.1",
            "l": [{"major": 0, "minor": 1, "patch": 0, "preRelease": null, "build": null}],
            "pk": {"version": {"major": 3, "minor": 4, "patch": 5, "preRelease": null, "build": null}},
            "eq": true,
            "isv": true,
        })
    );
}

#[test]
fn semver_rejects_what_is_not_a_version() {
    let error = eval_fails("import \"pkl:semver\"\nx = semver.Version(\"nope\")\n");
    assert!(
        error.ends_with("`nope` is not a valid semantic version number."),
        "{error}"
    );
    let error = eval_fails("import \"pkl:semver\"\nx: semver.Version = \"1.2.3\"\n");
    assert!(error.contains("but got type `String`"), "{error}");
}

#[test]
fn a_converter_is_keyed_by_the_semver_class() {
    let result = eval_with_converters(
        r#"
import "pkl:semver"
class Pkg { name: String; version: semver.Version }
pkgs: Listing<Pkg> = new { new { name = "a"; version = semver.Version("3.4.5-beta") } }
output {
  renderer = new JsonRenderer {
    converters {
      [semver.Version] = (v) -> v.toString()
    }
  }
}
"#,
    );
    assert_eq!(
        result["pkgs"],
        json!([{"name": "a", "version": "3.4.5-beta"}])
    );
}
