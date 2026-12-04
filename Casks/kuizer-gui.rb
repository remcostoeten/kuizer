cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.2"
  sha256 arm:   "4d1b155433b234a7f16f0d124617e7000f1d285ae7c7cb84caca250a47add02c",
         intel: "2937de54333c0f1eca328a5a8f2e80b147b150b52bc784e903dab8c5f23a6cf3"

  url "https://github.com/remcostoeten/kuizer/releases/download/v#{version}/kuizer-gui-#{arch}-apple-darwin.tar.xz"
  name "kuizer"
  desc "Desktop app for keyboard-driven disk cleanup"
  homepage "https://kuizer.app"

  livecheck do
    url :url
    strategy :github_latest
  end

  binary "kuizer-gui-#{arch}-apple-darwin/kuizer-gui"
end
