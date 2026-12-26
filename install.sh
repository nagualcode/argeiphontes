#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PLUGIN_NAME="Argeiphontes Lyre"

echo "Argeïphontes Lyre: summoning sixteen classic Mac OS electroacoustic engines..."

mkdir -p "$HOME/Library/Audio/Plug-Ins/Components"
mkdir -p "$HOME/Library/Audio/Plug-Ins/VST3"
mkdir -p "$HOME/Library/Audio/Plug-Ins/CLAP"
mkdir -p "$HOME/Library/Audio/Presets/Jardim Sonoro/$PLUGIN_NAME"

for bundle in "$SCRIPT_DIR/$PLUGIN_NAME.component"; do
  if [ -e "$bundle" ]; then
    rm -rf "$HOME/Library/Audio/Plug-Ins/Components/$(basename "$bundle")"
    cp -R "$bundle" "$HOME/Library/Audio/Plug-Ins/Components/"
    xattr -cr "$HOME/Library/Audio/Plug-Ins/Components/$(basename "$bundle")" 2>/dev/null || true
    echo "  Installed AUv2: $HOME/Library/Audio/Plug-Ins/Components/$(basename "$bundle")"
  fi
done

for bundle in "$SCRIPT_DIR/$PLUGIN_NAME.vst3"; do
  if [ -e "$bundle" ]; then
    rm -rf "$HOME/Library/Audio/Plug-Ins/VST3/$(basename "$bundle")"
    cp -R "$bundle" "$HOME/Library/Audio/Plug-Ins/VST3/"
    xattr -cr "$HOME/Library/Audio/Plug-Ins/VST3/$(basename "$bundle")" 2>/dev/null || true
    echo "  Installed VST3: $HOME/Library/Audio/Plug-Ins/VST3/$(basename "$bundle")"
  fi
done

for bundle in "$SCRIPT_DIR/$PLUGIN_NAME.clap"; do
  if [ -e "$bundle" ]; then
    rm -rf "$HOME/Library/Audio/Plug-Ins/CLAP/$(basename "$bundle")"
    cp -R "$bundle" "$HOME/Library/Audio/Plug-Ins/CLAP/"
    xattr -cr "$HOME/Library/Audio/Plug-Ins/CLAP/$(basename "$bundle")" 2>/dev/null || true
    echo "  Installed CLAP: $HOME/Library/Audio/Plug-Ins/CLAP/$(basename "$bundle")"
  fi
done

if [ -d "$SCRIPT_DIR/Presets" ]; then
  cp -R "$SCRIPT_DIR/Presets/"* "$HOME/Library/Audio/Presets/Jardim Sonoro/$PLUGIN_NAME/"
  echo "  Installed presets to ~/Library/Audio/Presets/Jardim Sonoro/$PLUGIN_NAME"
fi

killall -9 AudioComponentRegistrar 2>/dev/null || true
echo "Done. Restart your DAW to scan $PLUGIN_NAME."
