variable "RUNNER_TEMP" {
  default = "."
}

variable "TRACE7_OPPONENT_SHA256" {
  default = ""
}

target "browser-tests" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "browser-tests"
  output     = ["type=cacheonly"]
}

target "native-client" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "native-client"
  tags       = ["netrunner-native-client:ci"]
  output     = ["type=docker"]
}

target "native-tests" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "native-views"
  output     = ["type=cacheonly"]
}

target "native" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "runtime"
  tags       = ["netrunner-native:ci"]
  output     = ["type=docker"]
  args       = { TRACE7_OPPONENT_SHA256 = TRACE7_OPPONENT_SHA256 }
  contexts = TRACE7_OPPONENT_SHA256 == "" ? {} : {
    opponent-bundle = "${RUNNER_TEMP}/trace7-opponent"
  }
}

target "media-export" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "media-export"
  contexts   = { media-inventory = "${RUNNER_TEMP}/media-inventory" }
  output     = ["type=local,dest=${RUNNER_TEMP}/media-handoff"]
}
