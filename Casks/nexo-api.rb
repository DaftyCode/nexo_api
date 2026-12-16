cask "nexo-api" do
  version "1.0.2"

  on_arm do
    sha256 "55cc805f2f8181507df6228d0eba43d49c8bfd69990ae76a96929c9a41c4ecbe"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.2/Nexo.API_1.0.2_aarch64.dmg"
  end

  on_intel do
    sha256 "95203b7df82b19de8be47385ca6ca8b399f6a29d4ae6bd8e92cf92d06803c051"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.2/Nexo.API_1.0.2_x64.dmg"
  end

  name "Nexo API"
  desc "Open source API workspace for desktop and self-hosted servers"
  homepage "https://github.com/DaftyCode/nexo_api"

  depends_on :macos
  app "Nexo API.app"
end
