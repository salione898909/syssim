resource "google_compute_backend_service" "n0" {
  name        = format("%s-edge", var.cluster_name)
  protocol    = "HTTP"
  timeout_sec = 1
}

resource "google_cloud_run_v2_service" "n1" {
  name     = format("%s-checkout", var.cluster_name)
  location = "us-east1"
  labels   = { environment = var.environment }
  template {
    scaling {
      min_instance_count = 2
      max_instance_count = 2
    }
    containers {
      image = var.n1_image
      resources {
        limits = { cpu = "8", memory = "4096Mi" }
      }
    }
  }
}

resource "google_cloud_run_v2_service" "n2" {
  name     = format("%s-checkout-west", var.cluster_name)
  location = "europe-west1"
  labels   = { environment = var.environment }
  template {
    scaling {
      min_instance_count = 2
      max_instance_count = 12
    }
    containers {
      image = var.n2_image
      resources {
        limits = { cpu = "8", memory = "4096Mi" }
      }
    }
  }
}
