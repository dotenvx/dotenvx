require "dotenvx"
require "active_support/notifications"
require "rails/railtie"
require "pathname"

# Fix for rake tasks loading in development
#
# Dotenv loads environment variables when the Rails application is initialized.
# When running `rake`, the Rails application is initialized in development.
# Rails includes some hacks to set `RAILS_ENV=test` when running `rake test`,
# but rspec does not include the same hacks.
#
# See https://github.com/bkeepers/dotenv/issues/219
if defined?(Rake.application)
  task_regular_expression = /^(default$|parallel:spec|spec(:|$))/
  if Rake.application.top_level_tasks.grep(task_regular_expression).any?
    environment = Rake.application.options.show_tasks ? "development" : "test"
    Rails.env = ENV["RAILS_ENV"] ||= environment
  end
end

Dotenvx.instrumenter = ActiveSupport::Notifications

# Watch all loaded env files with Spring
begin
  require "spring/commands"
  ActiveSupport::Notifications.subscribe(/^dotenv/) do |*args|
    event = ActiveSupport::Notifications::Event.new(*args)
    Spring.watch event.payload[:env].filename if Rails.application
  end
rescue LoadError, ArgumentError
  # Spring is not available
end

module Dotenvx
  class Railtie < Rails::Railtie
    config.before_configuration { Dotenvx::Railtie.instance.load }

    def load
      return if @loaded

      Dotenvx.load(cwd: root.to_s, environment: Rails.env.to_s)
      @loaded = true
    end

    private

    def root
      Pathname.new(Rails.root || ENV["RAILS_ROOT"] || Dir.pwd)
    end
  end
end
