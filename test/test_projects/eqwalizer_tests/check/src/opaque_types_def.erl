%%% Copyright (c) Lukas Backström. All rights reserved.
%%%
%%% This source code is licensed under the Apache 2.0 license found in
%%% the LICENSE file in the root directory of this source tree.

-module(opaque_types_def).

-export([make/1, read/1, contravariant/0, invariant/0, phantom/0]).
-export_type([token/1, other/1, consumer/1, both/1, phantom/1]).

-opaque token(T) :: {token, T}.
-opaque other(T) :: {token, T}.
-opaque consumer(T) :: fun((T) -> ok).
-opaque both(T) :: {T, fun((T) -> ok)}.
-opaque phantom(_T) :: empty.

-spec make(T) -> token(T).
make(X) -> {token, X}.

-spec read(token(T)) -> T.
read({token, X}) -> X.

-spec contravariant() -> consumer(atom()).
contravariant() -> fun(_) -> ok end.

-spec invariant() -> both(ok).
invariant() -> {ok, fun(_) -> ok end}.

-spec phantom() -> phantom(ok).
phantom() -> empty.
