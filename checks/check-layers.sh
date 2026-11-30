#!/usr/bin/env bash
set -euo pipefail

# Parse Cargo's declared dependency graph, including optional and development dependencies.
cargo metadata --no-deps --format-version 1 --offline | jq -e '
  {
    "survivors_core": [],
    "survivors_gameplay": ["survivors_core"],
    "survivors_presentation": ["survivors_core", "survivors_gameplay"],
    "survivors_ui": ["survivors_core"],
    "survivors_tools": ["survivors_core"],
    "deadwatch": ["survivors_core", "survivors_gameplay", "survivors_presentation", "survivors_ui", "survivors_tools"]
  } as $allowed |
  [.packages[] | . as $package |
    if ($allowed | has($package.name) | not) then
      "Unclassified workspace package: \($package.name)"
    else
      .dependencies[] | select(.path != null) |
      .name as $dependency |
      select($allowed[$package.name] | index($dependency) | not) |
      "Forbidden dependency: \($package.name) -> \($dependency)"
    end
  ] |
  if length == 0 then true else error(join("\n")) end
'

if rg '\b(Transform|Mesh3d|Camera3d|Sprite)\b' apps/deadwatch/src/game crates/survivors_core/src crates/survivors_gameplay/src; then
  echo "Rendering types crossed the simulation boundary" >&2
  exit 1
fi
if rg 'crate::(game|app_state)|REPLAY_BUILD_ID' crates/survivors_gameplay/src crates/survivors_presentation/src crates/survivors_ui/src crates/survivors_tools/src; then
  echo "Reusable library depends on the application" >&2
  exit 1
fi
if rg 'ResMut<(Profile|PlayerBuild|Arsenal)>|NextState<GameState>' apps/deadwatch/src/ui.rs apps/deadwatch/src/ui; then
  echo "UI must submit gameplay requests instead of mutating progression or run state" >&2
  exit 1
fi
