%%% Copyright (c) Lukas Backström. All rights reserved.
%%%
%%% This source code is licensed under the Apache 2.0 license found in
%%% the LICENSE file in the root directory of this source tree.

-module(opaque_types_client).

-compile([export_all, nowarn_export_all]).

-type token(T) :: opaque_types_def:token(T).

-spec from_api() -> token(ok).
from_api() -> opaque_types_def:make(ok).

-spec to_api(token(T)) -> T.
to_api(X) -> opaque_types_def:read(X).

-spec construct_neg() -> token(ok).
construct_neg() -> {token, ok}.

-spec expose_neg(token(ok)) -> {token, ok}.
expose_neg(X) -> X.

-spec inspect_neg(token(ok)) -> ok.
inspect_neg({token, X}) -> X.

-spec inspect_with_guard(token(ok)) -> atom().
inspect_with_guard({token, X}) when is_atom(X) -> X.

-spec wrong_name_neg(token(ok)) -> opaque_types_def:other(ok).
wrong_name_neg(X) -> X.

-spec covariance(token(ok)) -> token(atom()).
covariance(X) -> X.

-spec covariance_neg(token(atom())) -> token(ok).
covariance_neg(X) -> X.

-spec contravariance() -> opaque_types_def:consumer(ok).
contravariance() -> opaque_types_def:contravariant().

-spec contravariance_neg(opaque_types_def:consumer(ok)) -> opaque_types_def:consumer(atom()).
contravariance_neg(X) -> X.

-spec invariance_neg() -> opaque_types_def:both(atom()).
invariance_neg() -> opaque_types_def:invariant().

-spec phantom() -> opaque_types_def:phantom(error).
phantom() -> opaque_types_def:phantom().

-spec generic_neg(opaque_types_def:other(ok)) -> ok.
generic_neg(X) -> opaque_types_def:read(X).

-spec identity(T) -> T.
identity(X) -> X.

-spec after_identity_neg(token(ok)) -> {token, ok}.
after_identity_neg(X) -> identity(X).

-nominal wrapped_token() :: token(ok).

-spec wrap(token(ok)) -> wrapped_token().
wrap(X) -> X.

-spec wrapped_expose_neg(wrapped_token()) -> {token, ok}.
wrapped_expose_neg(X) -> X.

-spec after_guard_neg(token(ok)) -> opaque_types_def:other(ok).
after_guard_neg(X) when is_tuple(X) -> X.

-spec invoke_neg(opaque_types_def:consumer(atom())) -> ok.
invoke_neg(X) -> X(ok).

-spec guarded_element(token(ok)) -> term().
guarded_element(X) when is_tuple(X) -> element(2, X).

-spec guarded_element_at(pos_integer(), token(ok)) -> term().
guarded_element_at(N, X) when is_tuple(X) -> element(N, X).

-spec guarded_setelement(token(ok)) -> tuple().
guarded_setelement(X) when is_tuple(X) -> setelement(2, X, changed).
