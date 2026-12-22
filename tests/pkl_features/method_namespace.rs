//! Methods have a namespace of their own: one may have the name of a
//! property, a class or a type alias of the same module or class, as
//! `pkl:semver` has `function Version(...)` and `class Version`. Expected
//! results are what `pkl` 0.31 prints for the same snippets.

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

#[test]
fn a_method_and_a_property_may_share_a_name() {
    let result = eval(
        r#"
function foo() = 2
foo = 1
x = foo() + foo
class A { function m() = 1; m = 2; r = m() + m }
a = new A {}
b = a.m() + a.m
viaModule = module.foo() + module.foo
"#,
    );
    assert_eq!(
        result,
        json!({"foo": 1, "x": 3, "a": {"m": 2, "r": 3}, "b": 3, "viaModule": 3})
    );
}

#[test]
fn a_local_method_and_a_property_may_share_a_name() {
    let result = eval(
        r#"
local function helper(x) = x * 2
helper = 10
xs = List(1, 2).map((it) -> helper(it) + helper)
obj { v = helper(1); w = helper }
"#,
    );
    assert_eq!(
        result,
        json!({"helper": 10, "xs": [12, 14], "obj": {"v": 2, "w": 10}})
    );
}

#[test]
fn a_variable_does_not_hide_a_method() {
    let result = eval(
        r#"
function f(x) = x
s = let (f = 3) f(4) + f
t = List(1).map((f) -> f(f)).first
"#,
    );
    assert_eq!(result, json!({"s": 7, "t": 1}));
}

#[test]
fn a_method_is_not_a_value_and_a_function_value_is_not_a_method() {
    let error = eval_fails("function f() = 1\nz = f\n");
    assert!(error.contains("Cannot find property `f`."), "{error}");
    let error = eval_fails("f = (a) -> a + 1\nz = f(1)\n");
    assert!(error.contains("Cannot find method `f`."), "{error}");
    let error = eval_fails("class A { function f() = 1 }\nhidden a = new A {}\nx = a.f\n");
    assert!(error.contains("Cannot find property `f`"), "{error}");
}

#[test]
fn two_methods_of_a_name_are_a_duplicate() {
    let error = eval_fails("function f() = 1\nfunction f(x) = x\n");
    assert!(
        error.contains("Duplicate definition of member `f`."),
        "{error}"
    );
}

#[test]
fn an_importer_reaches_a_method_and_a_property_of_one_name() {
    let temp = TestTempDir::new("pklr_method_namespace_import");
    std::fs::write(
        temp.path().join("lib.pkl"),
        "function size() = 7\nsize = 3\nclass C { function v() = 1; v = 2 }\n",
    )
    .unwrap();
    let path = temp.path().join("main.pkl");
    std::fs::write(
        &path,
        "import \"lib.pkl\"\na = lib.size() + lib.size\nc = new lib.C {}\nd = c.v() + c.v\n",
    )
    .unwrap();
    assert_eq!(
        pklr::eval_to_json(&path).unwrap(),
        json!({"a": 10, "c": {"v": 2}, "d": 3})
    );
}

#[test]
fn a_module_inherits_a_method_and_a_property_of_one_name() {
    let temp = TestTempDir::new("pklr_method_namespace_inherit");
    let write = |name: &str, source: &str| {
        let path = temp.path().join(name);
        std::fs::write(&path, source).unwrap();
        path
    };
    write(
        "base.pkl",
        "open module base\nfunction name() = \"method\"\nname = \"prop\"\nboth = name() + name\n",
    );
    let extending = write(
        "extending.pkl",
        "extends \"base.pkl\"\nfunction name() = \"child\"\nr = name() + name\ns = super.name()\n",
    );
    assert_eq!(
        pklr::eval_to_json(&extending).unwrap(),
        json!({"name": "prop", "both": "childprop", "r": "childprop", "s": "method"})
    );
    let amending = write("amending.pkl", "amends \"base.pkl\"\nname = \"amended\"\n");
    assert_eq!(
        pklr::eval_to_json(&amending).unwrap(),
        json!({"name": "amended", "both": "methodamended"})
    );
}

#[test]
fn a_subclass_may_add_a_property_with_the_name_of_an_inherited_method() {
    let result = eval(
        r#"
open class A { function g() = 1 }
class B extends A { g = 5; function h() = g() + g }
x = new B {}.h()
abstract class S { abstract function area(): Int; area: Int = 3 }
class Sq extends S { function area() = 4 }
y = new Sq {}.area + new Sq {}.area()
"#,
    );
    assert_eq!(result, json!({"x": 6, "y": 7}));
}

#[test]
fn a_method_is_no_entry_and_takes_no_part_in_equality() {
    let result = eval(
        r#"
class C { function g() = 1; g = 2 }
m = new C {}.toMap()
e = new C {} == new C {}
class T { function toString() = "str"; toString = "prop" }
s = "\(new T {})"
t = new T {}.toString
"#,
    );
    assert_eq!(
        result,
        json!({"m": {"g": 2}, "e": true, "s": "str", "t": "prop"})
    );
}

#[test]
fn a_constraint_calls_a_method_in_scope() {
    let result = eval(
        r#"
const function ok(n: Int): Boolean = n > 0
ok = false
a: Int(ok(this)) = 5
typealias Pos = Int(ok(this))
b: Pos = 6
"#,
    );
    assert_eq!(result, json!({"ok": false, "a": 5, "b": 6}));
}

#[test]
fn a_call_of_what_is_not_a_method_names_the_class_or_module() {
    for (source, message) in [
        ("o { v = 1 }\nr = o()\n", "Cannot find method `o`."),
        ("r = nope(1)\n", "Cannot find method `nope`."),
        ("x = 5\nr = x()\n", "Cannot find method `x`."),
        (
            "r = module.nope()\n",
            "Cannot find method `nope` in module `",
        ),
        (
            "obj { f = (x) -> x }\nr = obj.f(1)\n",
            "Cannot find method `f` in class `Dynamic`.",
        ),
        ("class A { f = (x) -> x + 1 }\nr = new A {}.f(1)\n", "#A`."),
        (
            "m = new Mapping { [\"a\"] = 1 }\nr = m.nope(1)\n",
            "Cannot find method `nope` in class `Mapping`.",
        ),
        (
            "l = new Listing { 1 }\nr = l.nope()\n",
            "Cannot find method `nope` in class `Listing`.",
        ),
        (
            "r = 1.nope()\n",
            "Cannot find method `nope` in class `Int`.",
        ),
        (
            "r = \"a\".nope()\n",
            "Cannot find method `nope` in class `String`.",
        ),
        (
            "r = List(1).nope()\n",
            "Cannot find method `nope` in class `List`.",
        ),
        (
            "r = Map(1, 2).nope()\n",
            "Cannot find method `nope` in class `Map`.",
        ),
        (
            "r = null.nope()\n",
            "Cannot find method `nope` in class `Null`.",
        ),
        (
            "r = ((x) -> x).nope()\n",
            "Cannot find method `nope` in class `Function1`.",
        ),
        (
            "r = 1.min.nope()\n",
            "Cannot find method `nope` in class `Duration`.",
        ),
        (
            "a = 1.getClass(1)\n",
            "Expected 0 function arguments but got 1.",
        ),
    ] {
        let error = eval_fails(source);
        assert!(error.contains(message), "{source}: {error}");
    }
}

#[test]
fn an_importer_cannot_call_a_property_of_a_module() {
    let temp = TestTempDir::new("pklr_method_namespace_import_property");
    std::fs::write(temp.path().join("dep.pkl"), "map = (n) -> n + 1\nv = 3\n").unwrap();
    for (call, message) in [
        ("Dep.map(41)", "Cannot find method `map` in module `dep`."),
        ("Dep.v()", "Cannot find method `v` in module `dep`."),
    ] {
        let path = temp.path().join("main.pkl");
        std::fs::write(
            &path,
            format!("import \"dep.pkl\" as Dep\nresult = {call}\n"),
        )
        .unwrap();
        let error = pklr::eval_to_json(&path).unwrap_err().to_string();
        assert!(error.contains(message), "{call}: {error}");
    }
}

#[test]
fn a_bare_call_reaches_a_method_of_this() {
    let result = eval(
        r#"
l = new Listing { 1; 5 } { [[toString().length == 1]] = 0 }
x: Listing<Int>(toList().length == 2) = new { 1; 2 }
class A { v = List(1, 2); function g() = v.map((it) -> toString()) }
r = new A {}.g().length
"#,
    );
    assert_eq!(result, json!({"l": [0, 0], "x": [1, 2], "r": 2}));
    let error = eval_fails("class A { function g() = nope() }\nr = new A {}.g()\n");
    assert!(error.contains("Cannot find method `nope`."), "{error}");
}

#[test]
fn semver_orders_prereleases_in_both_directions() {
    // The comparison reads a hidden member of each version from a `local`
    // method.
    let result = eval(
        r#"
import "pkl:semver"
local a = semver.Version("1.0.0-beta.11")
local b = semver.Version("1.0.0-beta.2")
x = a.isLessThan(b)
y = b.isLessThan(a)
z = semver.comparator.apply(a, b)
w = semver.comparator.apply(b, a)
local versions = List(
  "1.0.0", "1.0.0-rc.1", "1.0.0-beta.11", "1.0.0-beta.2", "1.0.0-beta",
  "1.0.0-alpha.beta", "1.0.0-alpha.1", "1.0.0-alpha", "2.0.0"
).map((it) -> semver.Version(it))
sorted = versions.sortWith(semver.comparator).map((it) -> it.toString())
"#,
    );
    assert_eq!(
        result,
        json!({
            "x": false,
            "y": true,
            "z": false,
            "w": true,
            "sorted": [
                "1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta",
                "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0", "2.0.0"
            ],
        })
    );
}

#[test]
fn a_local_method_reads_the_hidden_members_of_its_receiver() {
    let result = eval(
        r#"
class V {
  pre: Int = 0
  hidden ids = pre + 1
  function show(other: V) = helper(other)
  local function helper(other: V) = "\(ids) \(other.ids) \(pre) \(other.pre)"
}
local a = new V { pre = 11 }
local b = new V { pre = 2 }
x = a.show(b)
y = b.show(a)
"#,
    );
    assert_eq!(result, json!({"x": "12 3 11 2", "y": "3 12 2 11"}));
}

#[test]
fn a_narrowed_import_keeps_a_method_called_through_this_or_module() {
    let temp = TestTempDir::new("pklr_method_namespace_narrowed_import");
    std::fs::write(
        temp.path().join("lib.pkl"),
        r#"
const function f() = 42
function g() = this.f() + 1
class C { function h() = module.f() }
viaThis = this.f()
viaModule = module.f()
nullSafeThis = this?.f()
nullSafeModule = module?.f()
viaMethod = module.g()
viaClass = new C {}.h()
"#,
    )
    .unwrap();
    // Each property is read by an importer that reads nothing else.
    for (member, expected) in [
        ("viaThis", 42),
        ("viaModule", 42),
        ("nullSafeThis", 42),
        ("nullSafeModule", 42),
        ("viaMethod", 43),
        ("viaClass", 42),
    ] {
        let path = temp.path().join("main.pkl");
        std::fs::write(&path, format!("import \"lib.pkl\"\nx = lib.{member}\n")).unwrap();
        assert_eq!(
            pklr::eval_to_json(&path).unwrap(),
            json!({"x": expected}),
            "{member}"
        );
    }
}

#[test]
fn super_calls_a_method_and_not_a_property_that_holds_a_function() {
    let error = eval_fails(
        "open class A { f = (n) -> n + 1 }\nclass B extends A { function g() = super.f(2) }\nx = new B {}.g()\n",
    );
    assert!(
        error.contains("Cannot find method `f` in class `test#A`."),
        "{error}"
    );
    let result = eval(
        r#"
open class A { f = (n) -> n + 1; function m(n) = n + 1 }
open class B extends A {}
class C extends B {
  function m(n) = super.m(n) * 2
  function viaApply() = super.f.apply(2)
}
x = new C {}.m(2)
y = new C {}.viaApply()
"#,
    );
    assert_eq!(result, json!({"x": 6, "y": 3}));
}

#[test]
fn a_module_super_calls_a_method_and_not_a_property() {
    let temp = TestTempDir::new("pklr_method_namespace_module_super");
    std::fs::write(
        temp.path().join("base.pkl"),
        "open module base\nhidden f = (n) -> n + 1\nfunction m(n) = n + 1\n",
    )
    .unwrap();
    let path = temp.path().join("main.pkl");
    std::fs::write(&path, "extends \"base.pkl\"\nx = super.f(2)\n").unwrap();
    let error = pklr::eval_to_json(&path).unwrap_err().to_string();
    assert!(
        error.contains("Cannot find method `f` in module `base`."),
        "{error}"
    );
    std::fs::write(
        &path,
        "extends \"base.pkl\"\nfunction m(n) = super.m(n) * 2\nx = m(2)\ny = super.f.apply(2)\n",
    )
    .unwrap();
    assert_eq!(pklr::eval_to_json(&path).unwrap(), json!({"x": 6, "y": 3}));
}

#[test]
fn the_parser_names_a_method_as_it_is_written() {
    use pklr::parser::Entry;
    let source =
        "function f() = 1\nclass C { function g() = 2 }\nx = new { local function h() = 3 }\n";
    let tokens = pklr::lexer::lex(source).unwrap();
    for module in [
        pklr::parser::parse(&tokens).unwrap(),
        pklr::parser::parse_named(&tokens, source, "main.pkl").unwrap(),
    ] {
        let mut methods = Vec::new();
        fn collect(entries: &[Entry], methods: &mut Vec<String>) {
            for entry in entries {
                match entry {
                    Entry::Property(property) => {
                        if property.is_method {
                            methods.push(property.name.to_string());
                        }
                        if let Some(pklr::parser::Expr::New(_, body, _)) = &property.value {
                            collect(body, methods);
                        }
                    }
                    Entry::ClassDef(_, _, _, body) => collect(body, methods),
                    _ => {}
                }
            }
        }
        collect(&module.body, &mut methods);
        assert_eq!(methods, ["f", "g", "h"]);
    }
}
