# The API's logs in CloudWatch, and the alarms that email when something needs a person.
# Docker on the instance sends the api container's output here (awslogs driver, see deploy.sh).

resource "aws_cloudwatch_log_group" "api" {
  name              = "/${var.name}/api"
  retention_in_days = var.log_retention_days
}

resource "aws_sns_topic" "alerts" {
  name = "${var.name}-alerts"
}

# AWS emails a confirmation link first; alarms reach the address only after someone clicks it.
resource "aws_sns_topic_subscription" "alerts_email" {
  topic_arn = aws_sns_topic.alerts.arn
  protocol  = "email"
  endpoint  = coalesce(var.alert_email, var.budget_email)
}

locals {
  # Each alarm counts the log lines that match its pattern and emails on the first one.
  log_alarms = {
    pey-key-refused = {
      pattern     = "?\"answered 401\" ?\"answered 403\""
      description = "Pey refused the API key (401 or 403). Check the key in Secrets Manager; a new key needs an API restart."
    }
    api-errors = {
      pattern     = "{ $.level = \"ERROR\" }"
      description = "The API logged an ERROR: a request failed with a 500. Search the log group for level ERROR."
    }
  }
}

resource "aws_cloudwatch_log_metric_filter" "api" {
  for_each       = local.log_alarms
  name           = "${var.name}-${each.key}"
  log_group_name = aws_cloudwatch_log_group.api.name
  pattern        = each.value.pattern

  metric_transformation {
    name      = each.key
    namespace = var.name
    value     = "1"
  }
}

resource "aws_cloudwatch_metric_alarm" "api" {
  for_each            = local.log_alarms
  alarm_name          = "${var.name}-${each.key}"
  alarm_description   = each.value.description
  namespace           = var.name
  metric_name         = aws_cloudwatch_log_metric_filter.api[each.key].metric_transformation[0].name
  statistic           = "Sum"
  period              = 300
  evaluation_periods  = 1
  comparison_operator = "GreaterThanOrEqualToThreshold"
  threshold           = 1
  treat_missing_data  = "notBreaching"
  alarm_actions       = [aws_sns_topic.alerts.arn]
  ok_actions          = [aws_sns_topic.alerts.arn]
}
