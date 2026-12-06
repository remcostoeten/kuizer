cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.3"
  sha256 arm:   "39bfd920e1933fe192d5ed0c33b1188e374290be4164648765196f0648580262",
         intel: "64442e4ac35bbdf3ed7262d8b57e3bc3688656ff39f73c889e4d26608adfa64c"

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
