cask "kuizer-gui" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.3.5"
  sha256 arm:   "0bd0af0a572e6b4cd8962bacca4f4fccf212eb0d6d7bc0ae4b6d7d43042d8508",
         intel: "243a8af5d725edd3cc25d02a0334572e6727033e68083fa2a811be0877aab0e4"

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
