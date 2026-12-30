#!/bin/sh
# Prints the Homebrew formula of a release: homebrew-formula.sh <version> <SHA256SUMS>
set -eu
version=$1
sums=$2

download() {
  file="goat-join-v$version-$1.tar.gz"
  sum=$(awk -v file="$file" '$2 == file { print $1 }' "$sums")
  [ "${#sum}" -eq 64 ] || { echo "no checksum for $file" >&2; exit 1; }
  printf '      url "https://github.com/tomw1808/goat-agent-chat-iroh-client/releases/download/v%s/%s"\n' "$version" "$file"
  printf '      sha256 "%s"\n' "$sum"
}

mac_arm=$(download aarch64-apple-darwin)
mac_intel=$(download x86_64-apple-darwin)
linux_arm=$(download aarch64-unknown-linux-gnu)
linux_intel=$(download x86_64-unknown-linux-gnu)

cat <<EOF
class GoatJoin < Formula
  desc "MCP server that joins one PrivateGoat room with a ticket"
  homepage "https://github.com/tomw1808/goat-agent-chat-iroh-client"
  version "$version"
  license "MIT"

  on_macos do
    on_arm do
$mac_arm
    end
    on_intel do
$mac_intel
    end
  end

  on_linux do
    on_arm do
$linux_arm
    end
    on_intel do
$linux_intel
    end
  end

  def install
    bin.install "goat-join"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/goat-join --version")
  end
end
EOF
