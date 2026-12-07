/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is dual-licensed under either the MIT license found in the
 * LICENSE-MIT file in the root directory of this source tree or the Apache
 * License, Version 2.0 found in the LICENSE-APACHE file in the root directory
 * of this source tree. You may select, at your option, one of the
 * above-listed licenses.
 */

use elp_ide_db::RootDatabase;
use elp_ide_db::docs::Doc;
use elp_syntax::SyntaxToken;
use hir::InFile;
use hir::Semantic;

pub(crate) fn get_doc_for_token(
    db: &RootDatabase,
    sema: &Semantic,
    token: &InFile<SyntaxToken>,
) -> Option<Doc> {
    let docs = elp_ide_db::docs::Documentation::new(db, sema);
    Doc::from_reference(&docs, token)
}

#[cfg(test)]
mod tests {
    use elp_ide_db::RootDatabase;
    use elp_ide_db::elp_base_db::RootQueryDb;
    use elp_ide_db::elp_base_db::assert_eq_expected;
    use elp_ide_db::elp_base_db::fixture::WithFixture;
    use elp_ide_db::find_best_token;
    use hir::Semantic;
    use salsa::Setter;

    use crate::fixture;
    use crate::inlay_hints::InlayHintsConfig;
    use crate::inlay_hints::inlay_hints;

    #[test]
    fn otp_hover_uses_source_spec_as_its_only_header() {
        let (mut db, fixture) = RootDatabase::with_fixture(
            r#"
//- /src/caller.erl
-module(caller).
run() -> mnesia:dirty_~read(example, key).
//- /mnesia/src/mnesia.erl app:mnesia
-module(mnesia).
-export([dirty_read/2]).
-spec dirty_read(Tab::table(), Key::_) -> [tuple()].
dirty_read(_, _) -> [].
"#,
        );
        let app = db.file_app(fixture.files[1]).unwrap();
        let ebin = app.dir_path(&db).join("ebin");
        app.set_ebin(&mut db).to(Some(ebin));

        let sema = Semantic::new(&db);
        let token = find_best_token(&sema, fixture.position()).unwrap();
        let docs = super::get_doc_for_token(&db, &sema, &token).unwrap();
        let (header, description) = docs.markdown_text().split_once("\n\n-----\n\n").unwrap();
        assert_eq_expected!(
            "```erlang\n-spec dirty_read(Tab::table(), Key::_) -> [tuple()].\n```",
            header
        );
        assert!(
            !description.starts_with("```erlang\ndirty_read("),
            "{docs:?}"
        );
        assert!(description.contains("mnesia:read/3"), "{docs:?}");
    }

    #[test]
    fn otp_equiv_hover_uses_only_the_target_spec() {
        let (mut db, fixture) = RootDatabase::with_fixture(
            r#"
//- /src/caller.erl
-module(caller).
run() -> lists:s~eq(1, 3).
//- /stdlib/src/lists.erl app:stdlib
-module(lists).
-export([seq/2, seq/3]).
-spec seq(integer(), integer()) -> [integer()].
seq(From, To) -> seq(From, To, 1).
-spec seq(integer(), integer(), integer()) -> [integer()].
seq(_, _, _) -> [].
"#,
        );
        let app = db.file_app(fixture.files[1]).unwrap();
        let ebin = app.dir_path(&db).join("ebin");
        app.set_ebin(&mut db).to(Some(ebin));

        let sema = Semantic::new(&db);
        let token = find_best_token(&sema, fixture.position()).unwrap();
        let docs = super::get_doc_for_token(&db, &sema, &token).unwrap();
        let expected_header = "\
```erlang
-spec seq(integer(), integer(), integer()) -> [integer()].
```

> Equivalent to `seq(From, To, 1)`

";
        assert!(
            docs.markdown_text().starts_with(expected_header),
            "{docs:?}"
        );
        assert!(docs.markdown_text().contains("Returns a sequence"));
    }

    #[test]
    fn source_equiv_hover_uses_only_the_target_spec() {
        check(
            r#"
-module(caller).
-doc #{equiv => target(ok)}.
-spec wrapper() -> ok.
wrapper() -> target(ok).
-doc "Target description.".
-spec target(ok) -> ok.
target(Value) -> Value.
run() -> wrap~per().
"#,
            "```erlang\n-spec target(ok) -> ok.\n```\n\n> Equivalent to `target(ok)`\n\nTarget description.",
        );
    }

    #[test]
    fn hover_follows_source_equiv_targets() {
        check(
            r#"
//- /src/caller.erl
-module(caller).
-doc #{equiv => forward/0}.
wrapper() -> forward().
-doc #{equiv => target:documented(ok)}.
forward() -> target:documented(ok).
run() -> wrap~per().
//- /src/target.erl
-module(target).
-export([documented/1]).
-doc "Target description.".
documented(Value) -> Value.
"#,
            "equivalent to `forward/0`\n\n-----\n\nTarget description.",
        );
    }

    #[test]
    fn hover_keeps_equiv_note_when_source_targets_cycle() {
        check(
            r#"
-module(caller).
-doc #{equiv => other()}.
wrapper() -> ok.
-doc #{equiv => wrapper/0}.
other() -> ok.
run() -> wrap~per().
"#,
            "equivalent to `other()`",
        );
    }

    #[test]
    fn otp_lists_supply_hover_docs_and_inlay_hints() {
        let (mut db, fixture) = RootDatabase::with_fixture(
            r#"
//- /src/caller.erl
-module(caller).
run() ->
    lists:dupli~cate(2, item),
    lists:nth(1, [item]).
//- /stdlib/src/lists.erl app:stdlib
-module(lists).
-export([duplicate/2, nth/2]).
duplicate(Count, Value) -> {Count, Value}.
nth(Index, Items) -> {Index, Items}.
"#,
        );
        // The stub supplies definitions for resolution. The running OTP
        // service supplies documentation from its own stdlib BEAM.
        let lists_file = fixture.files[1];
        let app = db.file_app(lists_file).unwrap();
        let ebin = app.dir_path(&db).join("ebin");
        app.set_ebin(&mut db).to(Some(ebin));

        let position = fixture.position();
        let sema = Semantic::new(&db);
        let token = find_best_token(&sema, position).unwrap();
        let docs = super::get_doc_for_token(&db, &sema, &token).unwrap();
        let (_, description) = docs
            .markdown_text()
            .split_once("```erlang\nduplicate(N, Elem)\n```")
            .expect("hover should show the OTP signature");
        assert!(
            !description.trim().is_empty(),
            "hover should show the OTP description"
        );

        let hints = inlay_hints(
            &db,
            position.file_id,
            None,
            &InlayHintsConfig {
                parameter_hints: true,
            },
        );
        let labels: Vec<_> = hints.iter().map(|hint| hint.label.to_string()).collect();
        assert_eq_expected!(vec!["N", "Elem", "N", "List"], labels);
    }

    #[track_caller]
    fn check(fixture: &str, expected: &str) {
        let (analysis, fixture) = fixture::with_fixture(fixture);
        let docs = analysis
            .get_docs_at_position(fixture.position())
            .unwrap()
            .unwrap();
        let doc = docs.doc.unwrap();
        assert_eq!(doc.markdown_text(), expected);
    }

    #[test]
    fn local_type() {
        check(
            r#"
-module(main).
-export([main/0]).
-doc """
My integer
""".
-type my_integer() :: integer().

-spec main() -> my_in~teger().
main() -> 42.
"#,
            "\
```erlang
-type my_integer() :: integer().
```

-----

My integer",
        );
    }

    #[test]
    fn remote_type() {
        check(
            r#"
//- /src/main.erl
-module(main).
-export([main/0]).
-spec main() -> other:my_in~teger().
main() -> 42.

//- /src/other.erl
-module(other).
-doc """
My integer
""".
-export_type([my_integer/0]).
-type my_integer() :: integer().
"#,
            "\
```erlang
-type my_integer() :: integer().
```

-----

My integer",
        );
    }

    #[test]
    fn local_function() {
        check(
            r#"
-module(main).
-export([main/0]).

-doc """
My function
""".
-spec main() -> ok.
main() -> ok.

-spec caller() -> ok.
caller() -> ma~in().
"#,
            "\
```erlang
-spec main() -> ok.
```

-----

My function",
        );
    }

    #[test]
    fn internal_fun() {
        check(
            r#"
-module(main).
-export([main/0]).

-doc """
My function
""".
-spec main() -> ok.
main() -> ok.

-spec caller() -> ok.
caller() -> fun ma~in/0.
"#,
            "\
```erlang
-spec main() -> ok.
```

-----

My function",
        );
    }
}
