resource "aws_service_discovery_private_dns_namespace" "app" {
  name = format("%s.internal", var.cluster_name)
  vpc  = var.vpc_id
}

resource "aws_ecs_cluster" "app" {
  name = var.cluster_name
}

resource "aws_lb" "n0" {
  name               = format("%s-edge", var.cluster_name)
  load_balancer_type = "application"
  subnets            = var.subnet_ids
  security_groups    = var.security_group_ids
  idle_timeout       = 1
}

resource "aws_ecs_task_definition" "n1" {
  family                   = format("%s-orders", var.cluster_name)
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  cpu                      = "4096"
  memory                   = "8192"
  container_definitions = jsonencode([{
    name      = "orders"
    image     = "ghcr.io/syssim-app/orders:latest"
    essential = true
  }])
}

resource "aws_service_discovery_service" "n1" {
  name = "orders"
  dns_config {
    namespace_id   = aws_service_discovery_private_dns_namespace.app.id
    routing_policy = "MULTIVALUE"
    dns_records {
      ttl  = 10
      type = "A"
    }
  }
}

resource "aws_ecs_service" "n1" {
  name            = format("%s-orders", var.cluster_name)
  cluster         = aws_ecs_cluster.app.id
  task_definition = aws_ecs_task_definition.n1.arn
  launch_type     = "FARGATE"
  desired_count   = 4
  service_registries {
    registry_arn = aws_service_discovery_service.n1.arn
  }
  network_configuration {
    subnets         = var.subnet_ids
    security_groups = var.security_group_ids
  }
}

resource "aws_appautoscaling_target" "n1" {
  min_capacity       = 1
  max_capacity       = 4
  resource_id        = format("service/%s/%s", aws_ecs_cluster.app.name, aws_ecs_service.n1.name)
  scalable_dimension = "ecs:service:DesiredCount"
  service_namespace  = "ecs"
}

resource "aws_elasticache_parameter_group" "n2" {
  name   = format("%s-cache", var.cluster_name)
  family = "redis7"
  parameter {
    name  = "maxmemory-policy"
    value = "allkeys-lru"
  }
}

resource "aws_elasticache_replication_group" "n2" {
  replication_group_id = format("%s-cache", var.cluster_name)
  tags                 = { syssim_outage_mode = "fail_open" }
  description          = format("%s-cache", var.cluster_name)
  engine               = "redis"
  engine_version       = "7.1"
  node_type            = "cache.t4g.medium"
  num_cache_clusters   = 1
  parameter_group_name = aws_elasticache_parameter_group.n2.name
}

resource "aws_rds_cluster_parameter_group" "n3" {
  name   = format("%s-db", var.cluster_name)
  family = "aurora-postgresql15"
  parameter {
    name         = "max_connections"
    value        = "80"
    apply_method = "pending-reboot"
  }
}

resource "aws_rds_cluster" "n3" {
  cluster_identifier              = format("%s-db", var.cluster_name)
  engine                          = "aurora-postgresql"
  engine_version                  = "15"
  master_username                 = "syssim_admin"
  master_password                 = var.db_password
  storage_encrypted               = true
  db_cluster_parameter_group_name = aws_rds_cluster_parameter_group.n3.name
}

resource "aws_rds_cluster_instance" "n3" {
  count              = 3
  cluster_identifier = aws_rds_cluster.n3.id
  instance_class     = "db.r6g.large"
  engine             = aws_rds_cluster.n3.engine
}

resource "aws_sqs_queue" "n4" {
  name = format("%s-events-queue", var.cluster_name)
}
