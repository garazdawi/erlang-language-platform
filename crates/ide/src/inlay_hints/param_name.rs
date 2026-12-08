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
use elp_ide_db::docs::documented_parameter_names;
use elp_ide_db::elp_base_db::FileId;
use elp_syntax::TextRange;
use hir::AnyExpr;
use hir::Expr;
use hir::InFile;
use hir::ParamName;
use hir::Semantic;
use hir::Strategy;
use hir::fold::MacroStrategy;
use hir::fold::ParenStrategy;

use crate::InlayHint;
use crate::InlayHintLabel;
use crate::InlayHintsConfig;
use crate::InlayKind;

pub(super) fn hints(
    res: &mut Vec<InlayHint>,
    db: &RootDatabase,
    sema: &Semantic,
    config: &InlayHintsConfig,
    file_id: FileId,
    range_limit: Option<TextRange>,
) -> Option<()> {
    if !config.parameter_hints {
        return None;
    }
    let def_map = sema.def_map_local(file_id);
    for (_, def) in def_map.get_functions() {
        let function_id = InFile::new(file_id, def.function_id);
        let function_body = sema.to_function_body(function_id);
        function_body.fold_function(
            Strategy {
                macros: MacroStrategy::ExpandButIncludeMacroCall,
                parens: ParenStrategy::InvisibleParens,
            },
            (),
            &mut |acc, clause_id, ctx| {
                let AnyExpr::Expr(Expr::Call { target, args }) = ctx.item else {
                    return acc;
                };
                // Do not produce hints inside a macro.
                if ctx.in_macro.is_some() {
                    return acc;
                }
                let mut visible_args = args
                    .iter()
                    .enumerate()
                    .filter_map(|(index, arg)| {
                        let range = function_body.range_for_expr(clause_id, *arg)?;
                        (range.file_id == file_id
                            && range_limit.is_none_or(|limit| limit.contains_range(range.range)))
                        .then_some((index, *arg, range.range))
                    })
                    .peekable();
                if visible_args.peek().is_none() {
                    return acc;
                }
                let body = &function_body.body(clause_id);
                let Some(call_def) = target.resolve_call(args.len() as u32, sema, file_id, body)
                else {
                    return acc;
                };
                let documented_names = documented_parameter_names(db, &call_def);
                let clause = call_def.function_clauses.first();
                for (index, arg, range) in visible_args {
                    let param_name = documented_names
                        .as_ref()
                        .and_then(|names| names.get(index))
                        .map(String::as_str)
                        .or_else(|| match clause?.param_names.get(index)? {
                            ParamName::Name(name) => Some(name.as_str()),
                            ParamName::Default(_) => None,
                        });
                    if let Some(param_name) = param_name
                        && should_hint(param_name, &body[arg])
                    {
                        res.push(InlayHint {
                            range,
                            kind: InlayKind::Parameter,
                            label: InlayHintLabel::simple(param_name, None, None),
                        });
                    }
                }
                acc
            },
        )
    }
    Some(())
}

fn should_hint(param_name: &str, expr: &Expr) -> bool {
    if let Some(var) = expr.as_var() {
        var.as_string() != param_name.trim_start_matches('_')
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    use elp_ide_db::elp_base_db::assert_eq_expected;
    use elp_ide_db::elp_base_db::fixture::WithFixture;

    use crate::RootDatabase;
    use crate::inlay_hints::InlayHintsConfig;
    use crate::inlay_hints::inlay_hints;
    use crate::inlay_hints::tests::check_with_config;

    #[track_caller]
    fn check_params(fixture: &str) {
        check_with_config(
            InlayHintsConfig {
                parameter_hints: true,
            },
            fixture,
        );
    }

    #[test]
    fn param_hints_basic() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() -> sum(1,
           %% ^A
              2
           %% ^B
            ).
"#,
        );
    }

    #[test]
    fn param_hints_keep_argument_positions_when_range_skips_first_argument() {
        let (db, range) = RootDatabase::with_range(
            r#"
-module(main).
sum(First, Second) -> First + Second.
main() -> sum(1, ~2~).
"#,
        );
        let hints = inlay_hints(
            &db,
            range.file_id,
            Some(range.range),
            &InlayHintsConfig {
                parameter_hints: true,
            },
        );
        let expected = vec![(range.range, "Second".to_string())];
        let actual: Vec<_> = hints
            .into_iter()
            .map(|hint| (hint.range, hint.label.to_string()))
            .collect();
        assert_eq_expected!(expected, actual);
    }

    #[test]
    fn param_hints_variables_same_name() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() ->
  A = 1,
  B = 2,
  sum(A,
      B
     ).
"#,
        );
    }

    #[test]
    fn param_hints_variables_different_name() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() ->
  A = 1,
  X = 2,
  sum(A,
      X
   %% ^B
     ).
"#,
        );
    }

    #[test]
    fn param_hints_variables_underscore_same_name() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, _X) -> A.
main() ->
  A = 1,
  X = 2,
  sum(A,
      X
     ).
"#,
        );
    }

    #[test]
    fn param_hints_variables_underscore_different_name() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, _B) -> A.
main() ->
  A = 1,
  X = 2,
  sum(A,
      X
   %% ^_B
     ).
"#,
        );
    }

    #[test]
    fn param_hints_variables_expression() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() ->
  X = 2,
  sum(1 * (3 - 2),
   %% ^^^^^^^^^^^A
      X
   %% ^B
     ).
"#,
        );
    }

    #[test]
    fn param_hints_variables_multiple_calls() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() ->
  X = 2,
  sum(1 * (3 - 2),
   %% ^^^^^^^^^^^A
      X
   %% ^B
     ),
  sum(X,
   %% ^A
      X
   %% ^B
    ).
"#,
        );
    }

    #[test]
    fn param_hints_variables_wrong_arity() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() ->
  A = 1,
  sum(A).
"#,
        );
    }

    #[test]
    fn param_hints_variables_missing_param() {
        check_params(
            r#"
//- expect_parse_errors
-module(main).~
-compile(export_all).
sum(A, B) -> A + B.
main() ->
  A = 1,
  B = 2,
  sum(A, ).
"#,
        );
    }

    #[test]
    fn param_hints_skip_in_macro() {
        check_params(
            r#"
//- /src/main.erl
-module(main).~
-compile(warn_missing_spec).
-include("header.hrl").
-export([read_file/0]).
read_file() ->
    ?LOG(warning,
         [],
         "Sample", []).
//- /src/dep.erl
-module(dep).
-compile(export_all).
call(One, Two, Three = {_, _, _}) ->
    ok.
//- /src/header.hrl
-define(LAZY(X), fun() -> X end).
-define(LOG(Level, Opts, Format, Args),
    ?LAZY(
        dep:call(Level, Opts, #{})
    )()
).
"#,
        );
    }

    #[test]
    fn param_hints_variables_skip_default_names() {
        check_params(
            r#"
-module(main).~
-compile(export_all).
do(X, Y, #{}) -> A + B.
main() ->
  A = 1,
  B = 2,
  C = 3,
  do(A, B, C).
%%   ^ X
%%      ^ Y
"#,
        );
    }
}
