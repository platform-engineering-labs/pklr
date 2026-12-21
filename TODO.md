# TODO

Notes for the `separate-type-namespace` branch of this fork. Upstream issue:
jdx/pklr#575.

## What the branch does

A method whose module also declares a class or type alias of the same name is
bound under a key of its own (`parser::METHOD_KEY_PREFIX`), and the type keeps
the name. That is enough for `pkl:semver`, which the branch also adds. It is not
a separation of namespaces: every other method is still bound by its name,
beside properties and types.

## Not yet checked

- `scripts/conformance.py` against Apple's snippet tests, before and after the
  change. Upstream's CI runs it, and it is the measure of "what Pkl does": Pkl
  has no formal specification. About an hour.
- The instruction-count benchmarks (`mise run perf`), which upstream's CI gates
  on.

## Separate namespaces, properly

Pkl keeps types, methods and properties apart. pklr keeps all three in one map
for each scope and one for each object. About 64 places treat a method as a
property with a flag, about 53 identify a class by looking a value up, closures
copy a flattened scope, and the name analysis in `src/eval/analysis.rs` works
by name.

Estimates are of working time, made on 2026-12-21 from reading the code. None
of this has been tried, and the estimate for the first change on this branch
was low by a wide margin.

| Approach | What changes | Estimate | Risk |
|---|---|---|---|
| Give every method a key of its own, always | Method declarations, every call path, reflection, error text | 3 to 6 hours | Built-in methods are matched by name in Rust, so each of those paths needs checking |
| Separate maps for types, methods and properties | Scopes, object values, captures, name analysis, amending | 1 to 3 days | Touches most of the evaluator, and upstream changes daily |

The first gives what Pkl specifies, that a method never collides with a property
or a type, without changing the data model. Today this still fails, on upstream
as on this branch:

```pkl
function foo() = 2
foo = 1
x = foo() + foo   // pkl: 3; pklr: Cannot find method `foo`.
```

## Other bugs found on the way

All are on upstream `main` (641e388) and are not fixed here. The root causes
have not been traced.

1. A class method that calls a module function returning the method's own
   class fails when the class is used from another module. 1 to 2 hours.

   ```pkl
   // lib.pkl
   const function make(n: Int): Thing = new Thing { size = n }
   class Thing {
     size: Int
     function twice(): Thing = make(size * 2)
   }
   // main.pkl
   import "lib.pkl"
   b = lib.make(4).twice()   // pklr: Cannot find type `Thing`.
   ```

2. A type alias for a `Listing` of a class fails through an import. 1 to 2
   hours. It may share a cause with the first: a type name looked up in the
   importer's scope, not the declaring module's.

   ```pkl
   // lib.pkl, as above, with
   typealias Things = Listing<Thing>
   // main.pkl
   import "lib.pkl"
   e: lib.Things = new { lib.make(1) }   // pklr: Cannot find type `Thing`.
   ```

3. Reflecting on a module from inside it can hang. 1 to 3 hours.

   ```pkl
   import "pkl:reflect"
   function f(v: String): V = new V { major = v.toInt() }
   class V { major: Int }
   m = reflect.Module(module).methods.keys   // pkl: an error; pklr: never returns
   c = reflect.Module(module).classes.keys
   ```

4. A module that amends another is not refused for leaving a required property
   of it unset. Evaluating the base on its own is. Not estimated.

   ```pkl
   // base.pkl
   name: String
   other: Int = 1
   // child.pkl
   amends "base.pkl"
   other = 2   // pkl: Tried to read property `name` but its value is undefined.
               // pklr: { "other": 2 }
   ```

5. `tests/glob_access.rs`:
   `virtual_view_matches_pkl_for_read_globs_matching_directories` fails on a
   file system that ignores case (macOS), where `B.txt` and `b.txt` are one
   file.
