cask "nexo-api" do
  version "1.0.6"

  on_arm do
    sha256 "7b40489a065da1f773186aa560759230da758926a253bca4c38a9d47bc962abf"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.6/Nexo.API_1.0.6_aarch64.dmg"
  end

  on_intel do
    sha256 "4fb77af37e0ff929bb8aa6ab5d9623705bd48cbb6087df62439055360aeb6552"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.6/Nexo.API_1.0.6_x64.dmg"
  end

  name "Nexo API"
  desc "Open source API workspace for desktop and self-hosted servers"
  homepage "https://github.com/DaftyCode/nexo_api"

  depends_on :macos
  app "Nexo API.app"
end
