resource "aws_service_discovery_private_dns_namespace" "app_r1" {
  provider = aws.rep1
  name     = format("%s.internal", var.cluster_name)
  vpc      = var.vpc_id_r1
}

resource "aws_ecs_cluster" "app_r1" {
  provider = aws.rep1
  name     = var.cluster_name
}

resource "aws_service_discovery_private_dns_namespace" "app_r2" {
  provider = aws.rep2
  name     = format("%s.internal", var.cluster_name)
  vpc      = var.vpc_id_r2
}

resource "aws_ecs_cluster" "app_r2" {
  provider = aws.rep2
  name     = var.cluster_name
}

resource "aws_lb" "n0" {
  name               = format("%s-edge", var.cluster_name)
  load_balancer_type = "application"
  subnets            = var.subnet_ids
  security_groups    = var.security_group_ids
  idle_timeout       = 1
}

resource "aws_ecs_task_definition" "n1" {
  provider                 = aws.rep1
  family                   = format("%s-checkout", var.cluster_name)
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  cpu                      = "8192"
  memory                   = "16384"
  container_definitions = jsonencode([{
    name      = "checkout"
    image     = var.n1_image
    essential = true
  }])
}

resource "aws_service_discovery_service" "n1" {
  provider = aws.rep1
  name     = "checkout"
  dns_config {
    namespace_id   = aws_service_discovery_private_dns_namespace.app_r1.id
    routing_policy = "MULTIVALUE"
    dns_records {
      ttl  = 10
      type = "A"
    }
  }
}

resource "aws_ecs_service" "n1" {
  provider        = aws.rep1
  name            = format("%s-checkout", var.cluster_name)
  cluster         = aws_ecs_cluster.app_r1.id
  task_definition = aws_ecs_task_definition.n1.arn
  launch_type     = "FARGATE"
  desired_count   = 2
  service_registries {
    registry_arn = aws_service_discovery_service.n1.arn
  }
  network_configuration {
    subnets         = var.subnet_ids_r1
    security_groups = var.security_group_ids_r1
  }
}

resource "aws_appautoscaling_target" "n1" {
  provider           = aws.rep1
  min_capacity       = 2
  max_capacity       = 2
  resource_id        = format("service/%s/%s", aws_ecs_cluster.app_r1.name, aws_ecs_service.n1.name)
  scalable_dimension = "ecs:service:DesiredCount"
  service_namespace  = "ecs"
}

resource "aws_ecs_task_definition" "n2" {
  provider                 = aws.rep2
  family                   = format("%s-checkout-west", var.cluster_name)
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  cpu                      = "8192"
  memory                   = "16384"
  container_definitions = jsonencode([{
    name      = "checkout-west"
    image     = var.n2_image
    essential = true
  }])
}

resource "aws_service_discovery_service" "n2" {
  provider = aws.rep2
  name     = "checkout-west"
  dns_config {
    namespace_id   = aws_service_discovery_private_dns_namespace.app_r2.id
    routing_policy = "MULTIVALUE"
    dns_records {
      ttl  = 10
      type = "A"
    }
  }
}

resource "aws_ecs_service" "n2" {
  provider        = aws.rep2
  name            = format("%s-checkout-west", var.cluster_name)
  cluster         = aws_ecs_cluster.app_r2.id
  task_definition = aws_ecs_task_definition.n2.arn
  launch_type     = "FARGATE"
  desired_count   = 2
  service_registries {
    registry_arn = aws_service_discovery_service.n2.arn
  }
  network_configuration {
    subnets         = var.subnet_ids_r2
    security_groups = var.security_group_ids_r2
  }
}

resource "aws_appautoscaling_target" "n2" {
  provider           = aws.rep2
  min_capacity       = 2
  max_capacity       = 12
  resource_id        = format("service/%s/%s", aws_ecs_cluster.app_r2.name, aws_ecs_service.n2.name)
  scalable_dimension = "ecs:service:DesiredCount"
  service_namespace  = "ecs"
}

resource "aws_appautoscaling_policy" "n2" {
  provider           = aws.rep2
  name               = format("%s-checkout-west", var.cluster_name)
  policy_type        = "TargetTrackingScaling"
  resource_id        = aws_appautoscaling_target.n2.resource_id
  scalable_dimension = aws_appautoscaling_target.n2.scalable_dimension
  service_namespace  = aws_appautoscaling_target.n2.service_namespace
  target_tracking_scaling_policy_configuration {
    target_value       = 60
    scale_in_cooldown  = 4
    scale_out_cooldown = 2
    predefined_metric_specification {
      predefined_metric_type = "ECSServiceAverageCPUUtilization"
    }
  }
}
