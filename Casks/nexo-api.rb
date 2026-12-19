cask "nexo-api" do
  version "1.0.5"

  on_arm do
    sha256 "6abef2ace86155b7fc427124c1ee8e64988f2061a63c3ae17729c22209cd3fd1"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.5/Nexo.API_1.0.5_aarch64.dmg"
  end

  on_intel do
    sha256 "db82fcdf0e0694afa0257291fb7a2960d624048a087d810b4e8d99480178e921"
    url "https://github.com/DaftyCode/nexo_api/releases/download/v1.0.5/Nexo.API_1.0.5_x64.dmg"
  end

  name "Nexo API"
  desc "Open source API workspace for desktop and self-hosted servers"
  homepage "https://github.com/DaftyCode/nexo_api"

  depends_on :macos
  app "Nexo API.app"
end
