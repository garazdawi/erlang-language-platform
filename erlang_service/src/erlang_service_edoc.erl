%%% Copyright (c) Meta Platforms, Inc. and affiliates.
%%%
%%% This source code is licensed under both the MIT license found in the
%%% LICENSE-MIT file in the root directory of this source tree and the Apache
%%% License, Version 2.0 found in the LICENSE-APACHE file in the root directory
%%% of this source tree.
%%% % @format
-module(erlang_service_edoc).

-export([run/2]).

-type docs() ::
    #{
        module_doc := binary(),
        function_docs := [{{FunName :: atom(), FunArity :: arity()}, FunDoc :: binary()}],
        function_parameters => [{atom(), arity(), [atom()]}],
        function_equivs => [tuple()],
        type_docs := [{{TypeName :: atom(), TypeArity :: arity()}, TypeDoc :: binary()}]
    }.

run(_Id, [FileName]) ->
    {ok, serialize_docs(get_docs_for_src_file(FileName))}.

-spec serialize_docs(docs()) -> [{binary(), binary()}].
serialize_docs(#{
    module_doc := ModuleDoc,
    function_docs := FunctionDocs,
    type_docs := TypeDocs
} = Docs) when
    is_binary(ModuleDoc), is_list(FunctionDocs)
->
    lists:append([
        [{<<"MDC">>, ModuleDoc}],
        [serialize_function_doc(F) || F = {{_N, _A}, _D} <- FunctionDocs],
        [{<<"FPN">>, term_to_binary(Params)} || Params <- maps:get(function_parameters, Docs, [])],
        [{<<"FEQ">>, term_to_binary(Equiv)} || Equiv <- maps:get(function_equivs, Docs, [])],
        [serialize_type_doc(T) || T = {{_N, _A}, _D} <- TypeDocs]
    ]).

serialize_function_doc({{Name, Arity}, Doc}) when
    is_atom(Name), is_integer(Arity), is_binary(Doc)
->
    {<<"FDC">>,
        unicode:characters_to_binary(
            io_lib:format("~ts ~B ~ts", [Name, Arity, Doc])
        )}.

serialize_type_doc({{Name, Arity}, Doc}) when
    is_atom(Name), is_integer(Arity), is_binary(Doc)
->
    {<<"TDC">>,
        unicode:characters_to_binary(
            io_lib:format("~ts ~B ~ts", [Name, Arity, Doc])
        )}.

-spec get_docs_for_src_file(file:filename_all()) -> docs().
get_docs_for_src_file(FileName) ->
    case filename:extension(FileName) of
        ".erl" ->
            ModuleName = list_to_atom(filename:basename(FileName, ".erl")),
            try
                Docs =
                    case code:get_doc(ModuleName) of
                        {ok, DocV1} ->
                            DocV1;
                        {error, Reason} ->
                            throw(
                                lists:flatten(
                                    io_lib:format(
                                        "Failed to load docs via compiled beam for source file ~ts: "
                                        "~ts",
                                        [FileName, Reason]
                                    )
                                )
                            )
                    end,
                {docs_v1, _, _, _, _, _, Entries} = Docs,
                Parameters = function_parameters(Entries),
                Rendered = render_docs_v1(ModuleName, Docs, Parameters),
                Rendered#{function_parameters => [
                    {Name, Arity, Params}
                 || {{Name, Arity}, {Params, _}} <- maps:to_list(Parameters)
                ]}
            catch
                _:_E:_Trace ->
                    #{
                        module_doc => <<>>,
                        function_docs => [],
                        type_docs => []
                    }
            end;
        _ ->
            #{
                module_doc => <<>>,
                function_docs => [],
                type_docs => []
            }
    end.

% Format used by OTP docs for OTP >= 27
render_docs_v1(
    ModuleName,
    {docs_v1, _Anno, _BeamLang, <<"text/markdown">> = _Format, ModuleDoc0, _Metadata, Docs} =
        _DocsV1,
    Parameters
) ->
    ModuleDoc =
        case ModuleDoc0 of
            #{<<"en">> := En} -> En;
            _ -> <<>>
        end,
    Functions = function_doc_entries(Docs),
    Equivs = maps:from_list([
        {KNA, {Equiv, Target, Signature, Text}}
     || {{function, Name, Arity} = KNA, _, _, Doc, #{equiv := Equiv}} <- Docs,
        Doc =/= hidden,
        is_binary(Equiv),
        not has_markdown(Doc),
        {ok, Target, Signature, Text} <- [
            equiv_doc(Equiv, ModuleName, Functions, #{{ModuleName, Name, Arity} => true})
        ]
    ]),
    #{
        module_doc =>
            ModuleDoc,
        function_equivs => [
            {Name, Arity, Target, Equiv, Signature, Text}
         || {{function, Name, Arity}, {Equiv, Target, Signature, Text}} <- maps:to_list(Equivs)
        ],
        function_docs =>
            [
                begin
                    NA = kna_to_name_arity(KNA),
                    FDocEn = markdown_function_doc(FDoc, FMetadata, maps:find(KNA, Equivs)),
                    case maps:find(NA, Parameters) of
                        {ok, {_, Signature}} when FDoc =/= hidden ->
                            {NA, <<"```erlang\n", Signature/binary, "\n```\n\n", FDocEn/binary>>};
                        _ ->
                            {NA, FDocEn}
                    end
                end
             || {{function, _N, _A} = KNA, _FAnno, _FSig, FDoc, FMetadata} <- Docs,
                none =/= kna_to_name_arity(KNA)
            ],
        type_docs =>
            [
                begin
                    NA = kna_to_name_arity(KNA),
                    case FDoc of
                        #{<<"en">> := FDocEn} ->
                            FDocEn;
                        _ ->
                            case FMetadata of
                                #{equiv := Equiv} ->
                                    FDocEn = <<<<"equivalent to `">>/binary, Equiv/binary, <<"`">>/binary>>;
                                _ ->
                                    FDocEn = <<>>
                            end
                    end,
                    {NA, FDocEn}
                end
             || {{type, _N, _A} = KNA, _FAnno, _FSig, FDoc, FMetadata} <- Docs,
                none =/= kna_to_name_arity(KNA)
            ]
    };
% Format used by OTP docs for OTP < 27
render_docs_v1(
    ModuleName,
    {docs_v1, _Anno, _BeamLang, <<"application/erlang+html">> = _Format, _ModuleDoc, _Metadata, FunctionDocs} =
        DocsV1,
    _Parameters
) ->
    % Render using a standard, simple format - same as `h(ModuleName)` in the `erl` shell
    % See https://www.erlang.org/doc/man/shell_docs.html#description
    #{
        module_doc =>
            unicode:characters_to_binary(
                render_eep48_docs:render(ModuleName, DocsV1)
            ),
        function_docs =>
            [
                begin
                    {FName, FArity} = NA = kna_to_name_arity(KNA),
                    FDoc =
                        case render_eep48_docs:render(ModuleName, FName, FArity, DocsV1) of
                            {error, function_missing} ->
                                <<>>;
                            Res ->
                                unicode:characters_to_binary(Res)
                        end,
                    {NA, FDoc}
                end
             || {KNA, _FAnno, _FSig, _FDoc, _FMetadata} <- FunctionDocs,
                none =/= kna_to_name_arity(KNA)
            ],
        type_docs =>
            % No support for type docs in OTP 27
            []
    }.

has_markdown(#{<<"en">> := Text}) when byte_size(Text) > 0 -> true;
has_markdown(_) -> false.

markdown_function_doc(#{<<"en">> := Text}, _, _) when byte_size(Text) > 0 ->
    Text;
markdown_function_doc(Doc, #{equiv := Equiv}, Resolved) when
    Doc =/= hidden, is_binary(Equiv)
->
    Note = <<"equivalent to `", Equiv/binary, "`">>,
    case Resolved of
        {ok, {_, _, _, Text}} -> <<Note/binary, "\n\n", Text/binary>>;
        error -> Note
    end;
markdown_function_doc(_, _, _) ->
    <<>>.

equiv_doc(Equiv, Module, Functions, Seen) ->
    case equiv_target(Equiv, Module) of
        {ok, {TargetModule, Name, Arity} = MFA} when not is_map_key(MFA, Seen) ->
            case target_doc(MFA, Module, Functions) of
                {_, Signatures, #{<<"en">> := Text}, _} when byte_size(Text) > 0 ->
                    Signature =
                        case Signatures of
                            [First | _] -> First;
                            [] -> unicode:characters_to_binary(io_lib:format("~tp/~B", [Name, Arity]))
                        end,
                    {ok, MFA, Signature, Text};
                {TargetFunctions, _, Doc, #{equiv := Next}} when Doc =/= hidden ->
                    equiv_doc(Next, TargetModule, TargetFunctions, Seen#{MFA => true});
                _ ->
                    error
            end;
        _ ->
            error
    end.

target_doc({Module, Name, Arity}, Module, Functions) ->
    case maps:find({function, Name, Arity}, Functions) of
        {ok, {Signatures, Doc, Metadata}} -> {Functions, Signatures, Doc, Metadata};
        error -> none
    end;
target_doc({Module, Name, Arity}, _, _) ->
    try code:get_doc(Module) of
        {ok, {docs_v1, _, _, <<"text/markdown">>, _, _, Entries}} ->
            target_doc({Module, Name, Arity}, Module, function_doc_entries(Entries));
        _ ->
            none
    catch
        _:_ -> none
    end.

function_doc_entries(Entries) ->
    maps:from_list([
        {KNA, {Signatures, Doc, Metadata}}
     || {{function, _, _} = KNA, _, Signatures, Doc, Metadata} <- Entries
    ]).

equiv_target(Equiv, Module) when is_binary(Equiv) ->
    case parse_doc_expression(Equiv) of
        {ok, {call, _, Callee, Args}} ->
            doc_mfa(Callee, length(Args), Module);
        {ok, {op, _, '/', Callee, {integer, _, Arity}}} when Arity >= 0, Arity =< 255 ->
            doc_mfa(Callee, Arity, Module);
        _ ->
            error
    end;
equiv_target(_, _) ->
    error.

doc_mfa({atom, _, Name}, Arity, Module) -> {ok, {Module, Name, Arity}};
doc_mfa({remote, _, {atom, _, Module}, {atom, _, Name}}, Arity, _) ->
    {ok, {Module, Name, Arity}};
doc_mfa(_, _, _) -> error.

%% Use the signature chosen by the documentation producer. A Name/Arity
%% signature or a signature with patterns does not supply a full list of names.
function_parameters(Docs) ->
    maps:from_list([
        {{Name, Arity}, {Params, Signature}}
     || {{function, Name, Arity}, _, Signatures, _, _} <- Docs,
        {ok, Params, Signature} <- [signature_parameters(Signatures, Name, Arity)]
    ]).

signature_parameters([], _, _) ->
    error;
signature_parameters([Signature | Rest], Name, Arity) ->
    case signature_arguments(Signature, Name, Arity) of
        {ok, Params} -> {ok, Params, Signature};
        error -> signature_parameters(Rest, Name, Arity)
    end.

signature_arguments(Signature, Name, Arity) ->
    maybe
        {ok, {call, _, Callee, Args}} ?= parse_doc_expression(Signature),
        {ok, {_, Name, Arity}} ?= doc_mfa(Callee, length(Args), undefined),
        Params = [Var || {var, _, Var} <- Args, Var =/= '_'],
        Arity ?= length(Params),
        {ok, Params}
    else
        _ -> error
    end.

parse_doc_expression(Text) ->
    maybe
        Chars = unicode:characters_to_list(Text),
        true ?= is_list(Chars),
        {ok, Tokens, _} ?= erl_scan:string(Chars ++ "."),
        {ok, [Expr]} ?= erl_parse:parse_exprs(Tokens),
        {ok, Expr}
    else
        _ -> error
    end.

-spec kna_to_name_arity({atom(), atom(), arity()} | none) -> {atom(), arity()} | none.
kna_to_name_arity(none) ->
    none;
kna_to_name_arity({Kind, Name, Arity}) ->
    case {Kind, Arity} of
        {function, A} when is_integer(A) ->
            {Name, Arity};
        {type, A} when is_integer(A) ->
            {Name, Arity};
        _ ->
            none
    end.
