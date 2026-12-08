/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is dual-licensed under either the MIT license found in the
 * LICENSE-MIT file in the root directory of this source tree or the Apache
 * License, Version 2.0 found in the LICENSE-APACHE file in the root directory
 * of this source tree. You may select, at your option, one of the
 * above-listed licenses.
 */

//! Links to a module's or function's page under its app's docs URL.

use std::sync::Arc;

use elp_ide_db::docs::Documentation;
use elp_ide_db::elp_base_db::FileId;
use hir::Module;
use hir::NameArity;
use hir::Semantic;
use url::Url;

use crate::DocLink;
use crate::elp_ide_db::SymbolDefinition;

/// The page of `module`, if it has a `-moduledoc` and its app a docs URL.
pub fn module_doc_link(sema: &Semantic, module: &Module) -> Option<String> {
    if !module.has_moduledoc(sema.db) {
        return None;
    }
    let docs_url = docs_url(sema, module.file.file_id)?;
    let page = module_page(&docs_url, &module.name(sema.db).to_string())?;
    Some(page.into())
}

pub(crate) fn links(res: &mut Vec<DocLink>, docs: &Documentation<'_>, def: &SymbolDefinition) {
    let sema = docs.sema;
    match def {
        SymbolDefinition::Module(module) => {
            if let Some(uri) = module_doc_link(sema, module) {
                let title = module.name(sema.db).to_string();
                res.push(DocLink { title, uri });
            }
        }
        SymbolDefinition::Function(function_def) if function_def.exported => {
            let file_id = function_def.file.file_id;
            let link = docs
                .equiv_doc_target(file_id, &function_def.name)
                .filter(|target| {
                    sema.def_map(target.file_id)
                        .is_function_exported(&target.value)
                })
                .and_then(|target| function_doc_link(sema, target.file_id, &target.value))
                .or_else(|| {
                    if function_def.has_doc_attribute() {
                        function_doc_link(sema, file_id, &function_def.name)
                    } else {
                        None
                    }
                });
            res.extend(link);
        }
        _ => (),
    }
}

fn function_doc_link(sema: &Semantic, file_id: FileId, function: &NameArity) -> Option<DocLink> {
    let docs_url = docs_url(sema, file_id)?;
    let module_name = sema.module_name(file_id)?;
    let mut page = module_page(&docs_url, module_name.as_str())?;
    let anchor = function.as_label();
    page.set_fragment(Some(&anchor));
    Some(DocLink {
        title: format!("{}:{anchor}", module_name.as_str()),
        uri: page.into(),
    })
}

fn docs_url(sema: &Semantic, file_id: FileId) -> Option<Arc<Url>> {
    sema.db.file_app(file_id)?.docs_url(sema.db).clone()
}

/// `<docs_url>/<module>.html`, whether or not `docs_url` ends with a slash.
fn module_page(docs_url: &Url, module: &str) -> Option<Url> {
    let mut page = docs_url.clone();
    page.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .push(&format!("{module}.html"));
    Some(page)
}

#[cfg(test)]
mod tests {
    use crate::doc_links::tests::check_links;

    #[test]
    fn otp_equiv_links_to_the_target_function() {
        check_links(
            r#"
//- otp_apps:stdlib
//- /src/caller.erl
-module(caller).
run() -> lists:s~eq(1, 3).
"#,
            vec!["https://erlang.org/doc/man/lists.html#seq/3"],
        );
    }

    #[test]
    fn source_equiv_links_to_the_target_app() {
        check_links(
            r#"
//- /caller/src/caller.erl app:caller docs_url:https://example.com/caller
-module(caller).
-export([wrapper/0]).
-doc #{equiv => target:documented(ok)}.
wrapper() -> target:documented(ok).
run() -> wrap~per().
//- /target/src/target.erl app:target docs_url:https://example.com/target
-module(target).
-export([documented/1]).
-doc "Target description.".
documented(Value) -> Value.
"#,
            vec!["https://example.com/target/target.html#documented/1"],
        );
    }

    #[test]
    fn a_documented_otp_module_links_to_its_erlang_org_page() {
        check_links(
            r#"
 //- /opt/lib/stdlib-3.17/src/lists.erl otp_app:/opt/lib/stdlib-3.17
 -module(lists).
 -moduledoc "List processing functions.".
 -export([reverse/1]).
 reverse([]) -> [].
 //- /src/two.erl
 -module(two).
 a() ->
   list~s:reverse([]).
         "#,
            vec!["https://erlang.org/doc/man/lists.html"],
        )
    }

    #[test]
    fn a_documented_exported_otp_function_links_to_its_erlang_org_page() {
        check_links(
            r#"
 //- /opt/lib/stdlib-3.17/src/lists.erl otp_app:/opt/lib/stdlib-3.17
 -module(lists).
 -export([reverse/1]).
 -doc "Reverses a list.".
 reverse([]) -> [].
 //- /src/two.erl
 -module(two).
 a() ->
   lists:rev~erse([]).
         "#,
            vec!["https://erlang.org/doc/man/lists.html#reverse/1"],
        )
    }

    #[test]
    fn an_undocumented_module_has_no_link() {
        check_links(
            r#"
 //- /opt/lib/stdlib-3.17/src/lists.erl otp_app:/opt/lib/stdlib-3.17
 -module(lists).
 -export([reverse/1]).
 reverse([]) -> [].
 //- /src/two.erl
 -module(two).
 a() ->
   list~s:reverse([]).
         "#,
            vec![],
        )
    }

    #[test]
    fn an_undocumented_function_has_no_link() {
        check_links(
            r#"
 //- /opt/lib/stdlib-3.17/src/lists.erl otp_app:/opt/lib/stdlib-3.17
 -module(lists).
 -moduledoc "List processing functions.".
 -export([reverse/1]).
 reverse([]) -> [].
 //- /src/two.erl
 -module(two).
 a() ->
   lists:rev~erse([]).
         "#,
            vec![],
        )
    }

    #[test]
    fn a_documented_function_that_is_not_exported_has_no_link() {
        check_links(
            r#"
 //- /src/one.erl docs_url:https://example.com/docs
 -module(one).
 -doc "Says hello.".
 hello() -> ok.
 a() -> hel~lo().
         "#,
            vec![],
        )
    }

    #[test]
    fn a_module_links_under_its_apps_docs_url() {
        check_links(
            r#"
 //- /src/one.erl docs_url:https://example.com/docs
 -module(one).
 -moduledoc "Says hello.".
 -export([hello/0]).
 -doc "Says hello.".
 hello() -> ok.
 //- /src/two.erl
 -module(two).
 a() ->
   on~e:hello().
         "#,
            vec!["https://example.com/docs/one.html"],
        )
    }

    #[test]
    fn a_function_links_under_its_apps_docs_url() {
        check_links(
            r#"
 //- /src/one.erl docs_url:https://example.com/docs
 -module(one).
 -export([hello/0]).
 -doc "Says hello.".
 hello() -> ok.
 //- /src/two.erl
 -module(two).
 a() ->
   one:hel~lo().
         "#,
            vec!["https://example.com/docs/one.html#hello/0"],
        )
    }

    #[test]
    fn a_docs_url_with_a_trailing_slash_links_without_a_double_slash() {
        check_links(
            r#"
 //- /src/one.erl docs_url:https://example.com/docs/
 -module(one).
 -moduledoc "Says hello.".
 -export([hello/0]).
 hello() -> ok.
 //- /src/two.erl
 -module(two).
 a() ->
   on~e:hello().
         "#,
            vec!["https://example.com/docs/one.html"],
        )
    }

    #[test]
    fn an_app_without_a_docs_url_has_no_links() {
        check_links(
            r#"
 //- /src/one.erl
 -module(one).
 -moduledoc "Says hello.".
 -export([hello/0]).
 hello() -> ok.
 //- /src/two.erl
 -module(two).
 a() ->
   on~e:hello().
         "#,
            vec![],
        )
    }
}
