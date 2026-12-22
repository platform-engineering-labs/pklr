# TODO

Notes on what this fork changes, and on what it has of upstream. The change
that began it was asked for upstream as jdx/pklr issue 575.

## What is taken from upstream

The fork began at upstream `main` 641e388. Upstream's changes are taken one at
a time, when we want them, since what the fork changes does not merge with
everything upstream does.

| Upstream commit | What | Taken |
|---|---|---|
| b9e36e7 | `eval_with_resource_reads`: the files an evaluation reads as resources | 2026-12-22, unchanged |

## What the fork changes

**Methods have a namespace of their own,** as in Pkl: a method may have the
name of a property, a class or a type alias of the same module or class.

Pkl has two namespaces, not three. A class or type alias and a property of one
name are a duplicate member (`class Foo` beside `Foo = 5` is refused by `pkl`),
so those stay in one map. Only methods are apart.

Every method is bound under a key of its own, its name after
`parser::METHOD_KEY_PREFIX`, in the same maps as before. A call looks the key
up first; reflection, error messages and the parser's checks show the name as
written. The functions of a built-in module (`test.catch`) are bound the same
way. The branch also adds `pkl:semver`, which needed this.

Only a module parsed for the evaluator names its methods by the key
(`parser::parse_named_declarations`). `parser::parse` and `parse_named`, which
are public, name a method as it is written. `ObjectSource::entries`, which is
public too, gives the evaluator's own entries, and a method in them has the
key.

**A call names a method and nothing else.** What follows was accepted before
and is refused now, as `pkl` refuses it, with Pkl's message:

- a method read as a value (`local alias = f`, or `Listing(f)` as a
  constraint): `Cannot find property`;
- a call of a property or variable that holds a function (`f(1)`,
  `obj.f(1)`, `lib.f(1)`), which Pkl applies with `apply`:
  `Cannot find method`;
- a call of a property that holds something else (`obj.name()`, `o()`), which
  returned the value: `Cannot find method`.

`super.f(...)` is held to the same rule: it calls a method of the parent, and
`super.f.apply(...)` applies a property that holds a function.

A call of a method that does not exist says `Cannot find method` with the
class or module, where it said `unknown method` or `cannot call
non-function`. A bare call still reaches a method of `this` when no method of
that name is in scope (`[[toList().first < 3]]`). `toMap()` no longer holds
methods.

**Five bugs that were on upstream `main` (641e388) are fixed:**

1. A module function and a class that use each other. A function is captured
   with the bindings that exist when it is evaluated, and a class declared
   after it, because a method of the class calls the function, was not among
   them. A module's classes are now recorded as they are declared
   (`scope::declare_module_class`) and every call of a function of the module
   sees them under what it captured (`Scope::for_call`).
2. A `new { ... }` whose type is an alias of an imported module
   (`x: lib.Things = new { ... }`) was a `Dynamic`. The helpers that need only
   the shape of the type (`inferred_new_type`, `resolve_collection_type`,
   `resolve_alias_chain`, `expand_type_alias_name`) now read the alias the
   importer bound (`types::alias_of`).
3. A module that mirrors itself with `pkl:reflect` from two of its own
   properties never returned: each default mirrored the module, and so the
   other default. A module that is mirrored while it is being mirrored leaves
   the defaults out (`Evaluator::reflecting_without_defaults`).
4. A module that amends or extends another was not refused for leaving a
   required property of it unset. The properties a module leaves undefined are
   kept with its saved scope (`ModuleScopeSnapshot::undefined`) and inherited
   by the module that amends or extends it. A `local` of the same name gives
   the property nothing.
5. A `local` method read the hidden members the class computed for its
   defaults, not those of the object it was called on, so
   `semver.Version("1.0.0-beta.11").isLessThan(...)` compared the wrong
   identifiers. A call now layers the receiver's hidden members with its
   others (`eval_call`).

Checked against `pkl` 0.31.0:

- `scripts/conformance.py`: 657 of 659 JSON comparisons and 116 of 190 text
  ones pass. Against upstream `main` (641e388) nothing is broken and
  `basic/boolean.pkl` is fixed.
- `cargo test`: everything passes but the glob test listed below.
- About 200 files written for this work, which the tests in
  `tests/pkl_features/method_namespace.rs` and `module_scope.rs` are taken
  from.

## Not yet checked

- The instruction-count benchmarks (`mise run perf`), which upstream's CI gates
  on. A call now does one more map lookup, for the key, and a call of a
  module's function one more, for the module's classes.

## Still different from `pkl`

Found on the way and not fixed. All are on upstream `main` too.

1. An abstract method called from a property default of its abstract class is
   not found when a subclass implements it.

   ```pkl
   abstract class S { abstract function area(): Int; side: Int = area() }
   class Sq extends S { function area() = 4 }
   a = new Sq {}.side   // pkl: 4; pklr: Cannot find method `area`.
   ```

2. `reflect.Module` has no `classes` or `typeAliases`.

   ```pkl
   import "pkl:reflect"
   class V {}
   c = reflect.Module(module).classes.keys   // pkl: ["V"]; pklr: Cannot find property `classes`
   ```

3. A union property without a default and without a value is refused with
   pklr's own words (`union property 'u' has no selected default`), where Pkl
   says `Tried to read property `u` but its value is undefined.`
   `module.rs` recognises the error by those words (`NO_SELECTED_DEFAULT`).

4. Some errors name a class or module differently: `Version` for
   `pkl.semver#Version`, `Module` for `pkl.reflect#Module`, and
   `in object of type `Dynamic`` for `in module `m`` when `module.f` reads a
   method as a property.

5. `tests/glob_access.rs`:
   `virtual_view_matches_pkl_for_read_globs_matching_directories` fails on a
   file system that ignores case (macOS), where `B.txt` and `b.txt` are one
   file.
