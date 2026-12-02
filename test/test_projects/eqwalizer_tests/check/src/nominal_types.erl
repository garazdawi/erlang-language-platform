%%% Copyright (c) Lukas Backström. All rights reserved.
%%%
%%% This source code is licensed under the Apache 2.0 license found in
%%% the LICENSE file in the root directory of this source tree.

-module(nominal_types).

-export_type([meters/0]).
-compile([export_all, nowarn_export_all]).

-nominal meters() :: integer().
-nominal feet() :: integer().
-type foot_alias() :: feet().
-nominal centimeters() :: meters().
-nominal millimeters() :: centimeters().

-spec construct(integer()) -> meters().
construct(X) -> X.

-spec as_integer(meters()) -> integer().
as_integer(X) -> X.

-spec related(millimeters()) -> meters().
related(X) -> X.

-spec related_reverse(meters()) -> millimeters().
related_reverse(X) -> X.

-spec different_names_neg(meters()) -> feet().
different_names_neg(X) -> X.

-spec through_alias_neg(meters()) -> foot_alias().
through_alias_neg(X) -> X.

-spec peer_neg(centimeters()) -> feet().
peer_neg(X) -> X.

-nominal status() :: ok | error.
-nominal other_status() :: ok.

-spec after_guard_neg(status()) -> other_status().
after_guard_neg(X) when X =:= ok -> X.

-spec after_guard(status()) -> ok.
after_guard(X) when X =:= ok -> X.

-spec after_negative_guard_neg(status()) -> other_status().
after_negative_guard_neg(X) when X =/= error -> X.

-spec after_join_neg(boolean(), meters(), feet()) -> feet().
after_join_neg(Pick, M, F) ->
    X = case Pick of
        true -> M;
        false -> F
    end,
    X.

-spec after_structural_join_neg(boolean(), integer(), meters()) -> feet().
after_structural_join_neg(Pick, I, M) ->
    X = case Pick of
        true -> I;
        false -> M
    end,
    X.

-spec id(T) -> T.
id(X) -> X.

-spec after_identity_neg(meters()) -> feet().
after_identity_neg(X) -> id(X).

-nominal box(T) :: {T}.
-nominal other_box(T) :: {T}.

-spec unbox(box(T)) -> T.
unbox({X}) -> X.

-spec use_generic(box(ok)) -> ok.
use_generic(X) -> unbox(X).

-spec use_wrong_generic_neg(other_box(ok)) -> ok.
use_wrong_generic_neg(X) -> unbox(X).

-spec generic_arg_neg(box(ok)) -> box(error).
generic_arg_neg(X) -> X.

-nominal tree() :: leaf | {tree()}.
-nominal other_tree() :: leaf | {other_tree()}.

-spec recursive_neg(tree()) -> other_tree().
recursive_neg(X) -> X.

-spec structural_union(status()) -> ok | error.
structural_union(X) -> X.

-spec whole_pattern_neg(box(ok)) -> other_box(ok).
whole_pattern_neg(Value) -> X = {ok} = Value, X.

-nominal wrapped_status() :: status().

-spec nested_structural_union(wrapped_status()) -> ok | error.
nested_structural_union(X) -> X.

-type metered_integer() :: eqwalizer:inter(meters(), integer()).

-spec intersection() -> metered_integer().
intersection() -> 3.

-spec intersection_neg(metered_integer()) -> feet().
intersection_neg(X) -> X.
