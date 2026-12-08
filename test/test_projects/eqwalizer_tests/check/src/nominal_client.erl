%%% Copyright (c) Lukas Backström. All rights reserved.
%%%
%%% This source code is licensed under the Apache 2.0 license found in
%%% the LICENSE file in the root directory of this source tree.

-module(nominal_client).

-compile([export_all, nowarn_export_all]).

-nominal meters() :: integer().

-spec read(nominal_types:meters()) -> integer().
read(X) -> X.

-spec remote_neg(nominal_types:meters()) -> meters().
remote_neg(X) -> X.

-spec remote_union_neg(nominal_types:meters()) -> meters() | error.
remote_union_neg(X) -> X.
