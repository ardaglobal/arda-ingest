import { useState } from 'react';
import { ChevronDown, ChevronUp, AlertCircle, Sparkles } from 'lucide-react';
import type { PriorityTask } from '../api/types';

interface PriorityTasksProps {
  tasks: PriorityTask[];
  isLoading?: boolean;
  onGenerate?: () => void;
}

const PRIORITY_COLORS = {
  high: 'bg-red-100 text-red-700 border-red-200',
  medium: 'bg-yellow-100 text-yellow-700 border-yellow-200',
  low: 'bg-green-100 text-green-700 border-green-200',
};

const CATEGORY_ICONS: Record<string, string> = {
  financial: '💰',
  legal: '⚖️',
  compliance: '✓',
  review: '👁️',
  operational: '⚙️',
};

export default function PriorityTasks({
  tasks,
  isLoading,
  onGenerate,
}: PriorityTasksProps) {
  const [isExpanded, setIsExpanded] = useState(true);
  const [expandedTasks, setExpandedTasks] = useState<Set<number>>(new Set());

  const toggleTaskExpansion = (index: number) => {
    setExpandedTasks((prev) => {
      const newSet = new Set(prev);
      if (newSet.has(index)) {
        newSet.delete(index);
      } else {
        newSet.add(index);
      }
      return newSet;
    });
  };

  const getPriorityBadgeClass = (priority: string) => {
    return PRIORITY_COLORS[priority as keyof typeof PRIORITY_COLORS] || PRIORITY_COLORS.medium;
  };

  return (
    <div className="bg-white rounded-lg border border-gray-200">
      {/* Header */}
      <div className="p-4 border-b border-gray-200">
        <button
          onClick={() => setIsExpanded(!isExpanded)}
          className="w-full flex items-center justify-between"
        >
          <div className="flex items-center gap-2">
            <Sparkles className="w-5 h-5 text-purple-600" />
            <h2 className="text-xl font-semibold">AI-Generated Priority Tasks</h2>
            {tasks.length > 0 && (
              <span className="text-sm text-gray-600">({tasks.length})</span>
            )}
          </div>
          {isExpanded ? (
            <ChevronUp className="w-5 h-5 text-gray-500" />
          ) : (
            <ChevronDown className="w-5 h-5 text-gray-500" />
          )}
        </button>
      </div>

      {/* Content */}
      {isExpanded && (
        <div className="p-4">
          {isLoading ? (
            <div className="text-center py-8">
              <div className="inline-block animate-spin rounded-full h-8 w-8 border-b-2 border-purple-600"></div>
              <p className="mt-2 text-gray-600">Generating priority tasks...</p>
            </div>
          ) : tasks.length === 0 ? (
            <div className="text-center py-8">
              <AlertCircle className="w-12 h-12 mx-auto mb-2 text-gray-300" />
              <p className="text-gray-600 mb-4">No tasks generated yet.</p>
              {onGenerate && (
                <button
                  onClick={onGenerate}
                  className="px-4 py-2 bg-purple-600 text-white rounded-lg hover:bg-purple-700 transition-colors flex items-center gap-2 mx-auto"
                >
                  <Sparkles className="w-4 h-4" />
                  Generate Tasks
                </button>
              )}
            </div>
          ) : (
            <div className="space-y-3">
              {tasks.map((task, index) => {
                const isTaskExpanded = expandedTasks.has(index);
                const categoryIcon = CATEGORY_ICONS[task.category] || '📋';

                return (
                  <div
                    key={index}
                    className="border border-gray-200 rounded-lg overflow-hidden hover:border-gray-300 transition-colors"
                  >
                    <button
                      onClick={() => toggleTaskExpansion(index)}
                      className="w-full p-4 text-left hover:bg-gray-50 transition-colors"
                    >
                      <div className="flex items-start justify-between gap-3">
                        <div className="flex-1">
                          <div className="flex items-center gap-2 mb-2">
                            <span className="text-lg">{categoryIcon}</span>
                            <span
                              className={`text-xs px-2 py-1 rounded border font-medium ${getPriorityBadgeClass(
                                task.priority
                              )}`}
                            >
                              {task.priority.toUpperCase()}
                            </span>
                            <span className="text-xs text-gray-500 capitalize">
                              {task.category}
                            </span>
                          </div>
                          <h3 className="font-semibold text-gray-900">
                            {task.title}
                          </h3>
                        </div>
                        {isTaskExpanded ? (
                          <ChevronUp className="w-5 h-5 text-gray-400 flex-shrink-0" />
                        ) : (
                          <ChevronDown className="w-5 h-5 text-gray-400 flex-shrink-0" />
                        )}
                      </div>
                    </button>

                    {isTaskExpanded && (
                      <div className="px-4 pb-4 border-t border-gray-100">
                        <p className="text-sm text-gray-700 leading-relaxed mt-3">
                          {task.description}
                        </p>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}

          {/* Info Message */}
          {tasks.length > 0 && (
            <div className="mt-4 p-3 bg-purple-50 border border-purple-200 rounded text-sm text-purple-700">
              <p className="flex items-start gap-2">
                <Sparkles className="w-4 h-4 mt-0.5 flex-shrink-0" />
                <span>
                  These tasks were generated by AI based on the document's content and
                  structured data. Review and prioritize them according to your workflow.
                </span>
              </p>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
