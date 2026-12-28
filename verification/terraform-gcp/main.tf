resource "google_compute_backend_service" "n0" {
  name        = format("%s-edge", var.cluster_name)
  protocol    = "HTTP"
  timeout_sec = 1
}

resource "google_cloud_run_v2_service" "n1" {
  name     = format("%s-orders", var.cluster_name)
  location = var.region
  labels   = { environment = var.environment }
  template {
    scaling {
      min_instance_count = 2
      max_instance_count = 4
    }
    containers {
      image = "ghcr.io/syssim-app/orders:latest"
      resources {
        limits = { cpu = "4", memory = "2048Mi" }
      }
    }
  }
}

resource "google_redis_instance" "n2" {
  name           = format("%s-cache", var.cluster_name)
  region         = var.region
  memory_size_gb = 2
  labels         = { syssim_outage_mode = "fail_open" }
  redis_configs  = { maxmemory-policy = "allkeys-lru" }
}

resource "google_sql_database_instance" "n3" {
  name             = format("%s-db", var.cluster_name)
  region           = var.region
  database_version = "POSTGRES_15"
  root_password    = var.db_password
  settings {
    backup_configuration {
      enabled                        = true
      point_in_time_recovery_enabled = true
    }
    tier = "db-custom-2-7680"
    database_flags {
      name  = "max_connections"
      value = "80"
    }
  }
}

resource "google_sql_database_instance" "n3_read" {
  count                = 2
  name                 = format("%s-read-%d", format("%s-db", var.cluster_name), count.index)
  region               = var.region
  database_version     = "POSTGRES_15"
  master_instance_name = google_sql_database_instance.n3.name
  settings {
    tier = "db-custom-2-7680"
    database_flags {
      name  = "max_connections"
      value = "80"
    }
  }
}

resource "google_pubsub_topic" "n4" {
  name = format("%s-events-queue", var.cluster_name)
}

resource "google_pubsub_subscription" "n4" {
  name  = format("%s-events-queue", var.cluster_name)
  topic = google_pubsub_topic.n4.id
}
