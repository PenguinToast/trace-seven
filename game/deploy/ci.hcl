variable "RUNNER_TEMP" {
  default = "."
}

target "integration-ci" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "integration-ci"
  tags       = ["netrunner-integration:ci"]
  output     = ["type=docker"]
}

target "native-tests" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "native-tests"
  output     = ["type=cacheonly"]
}

target "native" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "runtime"
  tags       = ["netrunner-native:ci"]
  output     = ["type=docker"]
}

target "media-export" {
  dockerfile = "game/deploy/Dockerfile"
  target     = "media-export"
  contexts   = { media-inventory = "${RUNNER_TEMP}/media-inventory" }
  output     = ["type=local,dest=${RUNNER_TEMP}/media-handoff"]
}
