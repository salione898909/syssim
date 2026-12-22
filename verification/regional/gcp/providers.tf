terraform {
  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "= 6.12.0"
    }
  }
}

provider "google" {
  region  = var.region
  project = var.project_id
}
